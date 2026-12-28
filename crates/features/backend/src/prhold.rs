use std::sync::Arc;

use prw_core::log::{self, OrLog};
use prw_core::table::{Owner, Who};
use prw_fix::message::Open;
use prw_fix::Act;
use prw_merge::checks::CheckSession;
use prw_pr::engine::{Ctx, PR};
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_rebase::conflict::ConflictJob;
use prw_sessions::end::End;
use prw_sessions::lane::OfCtx;
use prw_sessions::record::Record;
use prw_sessions::unreadrow::UnreadRow;
use prw_sessions::SessionKey;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::error::Hold;
use crate::parts::BackendParts;

pub trait PrStarters {
    fn fix(&self, key: &str) -> Result<String, Hold>;
    fn conflicts(&self, key: &str) -> Result<String, Hold>;
    fn checks(&self, key: &str) -> Result<String, Hold>;
    fn rework(&self, key: &str) -> Result<String, Hold>;
    fn review(&self, key: &str) -> Result<String, Hold>;
}

pub struct LiveStarters<'a, L: CtxLane> {
    pub lane: &'a L,
    pub state_dir: &'a StateDir,
    pub parts: &'a dyn BackendParts,
    pub reg: &'a Arc<Registry>,
}

impl<L: CtxLane> PrStarters for LiveStarters<'_, L> {
    fn fix(&self, key: &str) -> Result<String, Hold> {
        let failed = |err: Failure| Hold::Failed(err.line);
        let read = self.lane.read(|ctx| {
            let Some(picture) = keep::Keep::on(ctx.conn)
                .picture(PR, key)?
                .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
            else {
                return Ok(None);
            };
            let open = Open::read(ctx, key, &picture)?;
            Ok::<_, Failure>(Some((picture, open)))
        });
        let Some((picture, open)) = read.map_err(failed)?.map_err(failed)? else {
            return Err(Hold::Failed(format!("{key}: no PR picture kept")));
        };
        let board = self.parts.board();
        let fixes = self
            .parts
            .fixes(self.state_dir, board.signed_in().then_some(board))
            .map_err(|err| Hold::Failed(err.to_string()))?;
        Act::start_as_in(self.lane, fixes, key, &picture, &open, true)
            .map_err(|err| Hold::Failed(err.to_string()))
    }

    fn conflicts(&self, key: &str) -> Result<String, Hold> {
        let rebases = self
            .parts
            .rebases(self.state_dir)
            .map_err(|err| Hold::Failed(err.to_string()))?;
        ConflictJob::of(rebases)
            .start_as_in(self.lane, key, true)
            .map_err(|err| Hold::Failed(err.to_string()))
    }

    fn checks(&self, key: &str) -> Result<String, Hold> {
        match (CheckSession { key }).begin_as_in(self.lane, self.parts.merge().as_ref(), true) {
            Ok(Some(Ok(message))) => Ok(message),
            Ok(Some(Err(why))) => Err(Hold::Failed(why)),
            Ok(None) => Ok(format!("{key}: check session already running")),
            Err(err) => Err(Hold::Failed(err.line)),
        }
    }

    fn rework(&self, key: &str) -> Result<String, Hold> {
        let board = self.parts.board();
        self.parts
            .ticket_run(self.state_dir, board.signed_in().then_some(board))
            .resume_rework_in(&OfCtx(self.lane), self.reg, key, clock::now())
            .map_err(|err| Hold::Failed(err.to_string()))
    }

    fn review(&self, key: &str) -> Result<String, Hold> {
        let pr = key
            .parse::<PrKey>()
            .map_err(|err| Hold::Failed(err.to_string()))?;
        let said = prw_reviews::Press::of(self.parts.reviews(self.state_dir)).now_with_in(
            self.lane,
            &pr,
            false,
            prw_types::AskFor::Full,
        );
        if said.ok {
            Ok(said.message)
        } else {
            Err(Hold::Failed(said.message))
        }
    }
}

struct Stopping {
    key: String,
    sessions: Vec<Record>,
}

pub struct PrHold;

impl PrHold {
    fn matches_stop(
        left: Pr,
        key: &str,
        repo: &str,
        ticket: Option<&prw_types::TicketKey>,
        session: &Record,
    ) -> bool {
        let Owner::Session(kind) = prw_pr::pr::def(left).owner else {
            return false;
        };
        if session.kind != kind {
            return false;
        }
        if session.pr == key {
            return true;
        }
        left == Pr::Reworking && Self::on_ticket_here(&session.key, ticket, repo)
    }

    fn may_match_stop(
        left: Pr,
        key: &str,
        repo: &str,
        ticket: Option<&prw_types::TicketKey>,
        unread: &UnreadRow,
    ) -> bool {
        unread.pr == key
            || left == Pr::Reworking
                && unread.key.as_ref().is_some_and(|own| {
                    Self::on_ticket_here(own, ticket, repo) && unread.may_work_on(&own.to_string())
                })
    }

    fn on_ticket_here(own: &SessionKey, ticket: Option<&prw_types::TicketKey>, repo: &str) -> bool {
        ticket.is_some()
            && own.ticket() == ticket
            && own
                .part_repo()
                .is_none_or(|part_repo| part_repo.as_str() == repo)
    }

    pub(crate) fn stop_in(lane: &impl CtxLane, pr: &PrKey, end: &End<'_>) -> (bool, String) {
        let asked = pr.clone();
        let stopping = match lane.write(move |ctx| Self::stop_plan(ctx, &asked)) {
            Ok(Ok(stopping)) => stopping,
            Ok(Err(why)) | Err(why) => return (false, why.line),
        };
        let by = OfCtx(lane);
        let ended = stopping
            .sessions
            .iter()
            .filter(|session| {
                end.close_in(&by, session)
                    .inspect_err(|why| {
                        log::action(&format!(
                            "{}: stop did not end its session {}: {why}",
                            stopping.key, session.id
                        ));
                    })
                    .is_ok()
            })
            .count();
        Self::stopped(&stopping.key, ended)
    }

    pub fn stopped(key: &str, ended: usize) -> (bool, String) {
        (true, format!("{key}: stopped ({ended} session(s) ended)"))
    }

    fn tracked(ctx: &Ctx, key: &str) -> Result<PullRequest, Failure> {
        PullRequest::read(ctx, key)?.ok_or_else(|| usage(format!("{key}: not tracked")))
    }

    fn stop_plan(ctx: &mut Ctx, pr: &PrKey) -> Result<Stopping, Failure> {
        let key = pr.to_string();
        let card = Self::tracked(ctx, &key)?;
        let left = card.state();
        let picture = ctx.pictures.get(ctx.conn, &key)?;
        let ticket = picture.and_then(|picture| picture.ticket.clone());
        let sessions = Record::live_that(
            ctx.conn,
            |session| Self::matches_stop(left, &key, pr.repo(), ticket.as_ref(), session),
            |unread| Self::may_match_stop(left, &key, pr.repo(), ticket.as_ref(), unread),
        )
        .map_err(refused)?;
        card.stop(ctx)?;
        if left == Pr::Reworking {
            if let Some(ref ticket) = ticket {
                let work = prw_tickets::ticket::Ticket::of(ctx.conn, ticket.as_str());
                if work.takes(ctx.reg, prw_tickets::event::StepEvent::Stop, Who::You) {
                    work.move_as(
                        ctx.conn,
                        ctx.reg,
                        prw_tickets::event::StepEvent::Stop,
                        Who::You,
                        None,
                        ctx.now,
                    )
                    .or_log("stop ticket");
                }
            }
        }
        Ok(Stopping { key, sessions })
    }

    pub fn resume_in(starters: &LiveStarters<'_, impl CtxLane>, pr: &PrKey) -> (bool, String) {
        Self::resume_with(starters.lane, &pr.to_string(), starters)
    }

    fn resumed(ctx: &mut Ctx, key: &str) -> Result<(Pr, Option<prw_pr::engine::PrGate>), Failure> {
        let pr = Self::tracked(ctx, key)?;
        let gate = if pr.is_waiting_for_gate() {
            pr.gate(ctx)?
        } else {
            None
        };
        let target = pr.resume(ctx)?;
        Ok((target, gate))
    }

    fn settled(
        ctx: &mut Ctx,
        key: &str,
        started: Result<String, Hold>,
        gate: Option<prw_pr::engine::PrGate>,
        target: Pr,
    ) -> (bool, String) {
        match started {
            Ok(message) => {
                if let Err(err) = PullRequest::forget_stopped(ctx, key) {
                    return (false, err.line);
                }
                (true, message)
            }
            Err(why) => {
                if let Ok(Some(moved)) = PullRequest::read(ctx, key) {
                    if let Some(gate) = gate {
                        moved
                            .hold_for_gate(ctx, target, &gate.limit, gate.until)
                            .or_log("restore pr gate");
                    } else {
                        moved.stop(ctx).or_log("stop pr");
                    }
                }
                (false, why.to_string())
            }
        }
    }

    pub fn resume_with(
        lane: &impl CtxLane,
        key: &str,
        starters: &dyn PrStarters,
    ) -> (bool, String) {
        let own = key.to_string();
        let (left, gate) = match lane.write(move |ctx| Self::resumed(ctx, &own)) {
            Ok(Ok(found)) => found,
            Ok(Err(why)) | Err(why) => return (false, why.line),
        };
        let started = match left {
            Pr::Fixing => starters.fix(key),
            Pr::ConflictsWithMain => starters.conflicts(key),
            Pr::CheckFailing => starters.checks(key),
            Pr::Reworking => starters.rework(key),
            Pr::InReview => starters.review(key),
            other => Err(Hold::Failed(format!("{key}: cannot resume {}", other.id()))),
        };
        let own = key.to_string();
        lane.write(move |ctx| Self::settled(ctx, &own, started, gate, left))
            .unwrap_or_else(|why| (false, why.line))
    }
}

#[cfg(test)]
#[path = "tests/prhold.rs"]
mod tests;
