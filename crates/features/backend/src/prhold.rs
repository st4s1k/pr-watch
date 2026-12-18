use prw_core::log::OrLog;
use prw_core::table::{Owner, Who};
use prw_fix::message::Open;
use prw_fix::Act;
use prw_merge::checks::CheckSession;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_rebase::conflict::ConflictJob;
use prw_sessions::end::End;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::error::Hold;
use crate::parts::BackendParts;
use crate::presslane::PressLane;
use crate::sessions::RuntimeLane;

pub trait PrStarters {
    fn fix(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold>;
    fn conflicts(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold>;
    fn checks(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold>;
    fn rework(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold>;
}

pub struct LiveStarters<'a> {
    pub state_dir: &'a StateDir,
    pub parts: &'a dyn BackendParts,
}

impl PrStarters for LiveStarters<'_> {
    fn fix(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold> {
        let Some(picture) = keep::Keep::on(ctx.conn)
            .picture(PR, key)
            .map_err(|err| Hold::Failed(err.line))?
            .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
        else {
            return Err(Hold::Failed(format!("{key}: no PR picture kept")));
        };
        let open = Open::read(ctx, key, &picture).map_err(|err| Hold::Failed(err.line))?;
        let board = self.parts.board();
        let fixes = self
            .parts
            .fixes(self.state_dir, board.signed_in().then_some(board))
            .map_err(|err| Hold::Failed(err.to_string()))?;
        Act::start(ctx, fixes, key, &picture, &open).map_err(|err| Hold::Failed(err.to_string()))
    }

    fn conflicts(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold> {
        let board = self.parts.board();
        let rebases = self
            .parts
            .rebases(self.state_dir, board.signed_in().then_some(board))
            .map_err(|err| Hold::Failed(err.to_string()))?;
        ConflictJob::of(rebases)
            .start(ctx, key)
            .map_err(|err| Hold::Failed(err.to_string()))
    }

    fn checks(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold> {
        match (CheckSession { key }).begin(ctx, &self.parts.checks()) {
            Ok(Some(Ok(message))) => Ok(message),
            Ok(Some(Err(why))) => Err(Hold::Failed(why)),
            Ok(None) => Ok(format!("{key}: check session already running")),
            Err(err) => Err(Hold::Failed(err.line)),
        }
    }

    fn rework(&self, ctx: &mut Ctx, key: &str) -> Result<String, Hold> {
        let board = self.parts.board();
        self.parts
            .ticket_run(self.state_dir, board.signed_in().then_some(board))
            .resume_rework(ctx, key)
            .map_err(|err| Hold::Failed(err.to_string()))
    }
}

pub struct Stopping {
    key: String,
    sessions: Vec<Record>,
}

pub struct PrHold;

impl PrHold {
    pub fn stop(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        pr: &PrKey,
    ) -> (bool, String) {
        let end = End::of(state_dir, parts.sessions(), parts.programs());
        Self::stop_with(ctx, pr, &end)
    }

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
        let Some(ticket) = ticket else {
            return false;
        };
        left == Pr::Reworking
            && session.key.ticket() == Some(ticket)
            && session
                .key
                .part_repo()
                .is_none_or(|part_repo| part_repo.as_str() == repo)
    }

    pub fn stop_with(ctx: &mut Ctx, pr: &PrKey, end: &End<'_>) -> (bool, String) {
        let stopping = match Self::stop_plan(ctx, pr) {
            Ok(stopping) => stopping,
            Err(said) => return said,
        };
        let ended = stopping
            .sessions
            .iter()
            .filter(|session| end.close(ctx.conn, session).is_ok())
            .count();
        Self::stopped(&stopping.key, ended)
    }

    pub(crate) fn stop_in(lane: &PressLane, pr: &PrKey) -> (bool, String) {
        let asked = pr.clone();
        let stopping = match lane.write(move |ctx| Self::stop_plan(ctx, &asked)) {
            Ok(Ok(stopping)) => stopping,
            Ok(Err(said)) => return said,
            Err(why) => return (false, why.to_string()),
        };
        let runtime = lane.runtime;
        let parts = &*runtime.parts;
        let end = End::of(&runtime.state_dir, parts.sessions(), parts.programs());
        let by = RuntimeLane(runtime);
        let ended = stopping
            .sessions
            .iter()
            .filter(|session| end.close_in(&by, session).is_ok())
            .count();
        Self::stopped(&stopping.key, ended)
    }

    pub fn stopped(key: &str, ended: usize) -> (bool, String) {
        (true, format!("{key}: stopped ({ended} session(s) ended)"))
    }

    pub fn stop_plan(ctx: &mut Ctx, pr: &PrKey) -> Result<Stopping, (bool, String)> {
        let key = pr.to_string();
        let card = match PullRequest::read(ctx, &key) {
            Ok(Some(card)) => card,
            Ok(None) => return Err((false, format!("{key}: not tracked"))),
            Err(err) => return Err((false, err.line)),
        };
        let left = card.state();
        if let Err(err) = card.stop(ctx) {
            return Err((false, err.line));
        }
        let ticket = keep::Keep::on(ctx.conn)
            .picture(PR, &key)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
            .and_then(|picture| picture.ticket);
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
        let sessions = Record::live(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|session| Self::matches_stop(left, &key, pr.repo(), ticket.as_ref(), session))
            .collect();
        Ok(Stopping { key, sessions })
    }

    pub fn resume(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        pr: &PrKey,
    ) -> (bool, String) {
        let starters = LiveStarters { state_dir, parts };
        Self::resume_with(ctx, &pr.to_string(), &starters)
    }

    pub fn resume_with(ctx: &mut Ctx, key: &str, starters: &dyn PrStarters) -> (bool, String) {
        let card = match PullRequest::read(ctx, key) {
            Ok(Some(card)) => card,
            Ok(None) => return (false, format!("{key}: not tracked")),
            Err(err) => return (false, err.line),
        };
        let left = match card.resume(ctx) {
            Ok(left) => left,
            Err(err) => return (false, err.line),
        };
        let started = match left {
            Pr::Fixing => starters.fix(ctx, key),
            Pr::ConflictsWithMain => starters.conflicts(ctx, key),
            Pr::CheckFailing => starters.checks(ctx, key),
            Pr::Reworking => starters.rework(ctx, key),
            other => Err(Hold::Failed(format!("{key}: cannot resume {}", other.id()))),
        };
        match started {
            Ok(message) => {
                if let Err(err) = PullRequest::forget_stopped(ctx, key) {
                    return (false, err.line);
                }
                (true, message)
            }
            Err(why) => {
                if let Ok(Some(moved)) = PullRequest::read(ctx, key) {
                    moved.stop(ctx).or_log("stop pr");
                }
                (false, why.to_string())
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/prhold.rs"]
mod tests;
