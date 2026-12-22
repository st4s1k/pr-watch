use prw_core::log;
use prw_core::programs::Programs;
use prw_core::session::{Kind, Life};
use prw_core::sessions::Sessions;
use prw_pr::debate::Debate;
use prw_pr::engine::Ctx;
use prw_pr::items::ItemRow;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_sessions::{end::End, lane::OfCtx, record::Record, unreadrow::UnreadRow};
use prw_store::keep;
use prw_types::failure::{refused, Failure};
use prw_types::statedir::StateDir;

use crate::pass::ReviewPass;
use crate::reviewrules::Rules;
use crate::start::Start;

const ENDED: &str = "private-ended";

pub struct Workers {
    pub prs: Vec<String>,
    pub read: Vec<String>,
}

impl Workers {
    pub fn add(&mut self, key: String) {
        if !self.prs.contains(&key) {
            self.prs.push(key.clone());
        }
        if !self.read.contains(&key) {
            self.read.push(key);
        }
    }
}

pub struct Close<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
}

pub struct Holder {
    pub id: String,
    kind: Kind,
    state: &'static str,
    at: i64,
}

impl Holder {
    pub fn card(&self) -> serde_json::Value {
        serde_json::json!({
            "session": self.id, "state": self.state,
            "at": prw_types::clock::stamp(self.at),
        })
    }

    fn at_work(&self) -> bool {
        matches!(self.state, "working" | "waits_for_approval")
    }

    pub fn takes_worker(&self, paused: &[String], pr: &str) -> bool {
        self.kind != Kind::Review
            || (self.state != "open_in_terminal" && !paused.iter().any(|key| key == pr))
    }
}

impl<'a> Close<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
        }
    }

    pub fn pass_ended(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(ENDED, key, &ctx.now.to_string())
    }

    pub fn pass_began(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(ENDED, key)
    }

    fn ended(ctx: &Ctx, key: &str) -> Result<Option<i64>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(ENDED, key)?
            .and_then(|at| at.parse::<i64>().ok()))
    }

    fn busy(session: &Record, ended: i64) -> bool {
        matches!(session.state.as_str(), "working" | "waits_for_approval")
            && session.event_at > ended
    }

    fn fresh(session: &Record, ended: i64) -> bool {
        ended < session.began
            && (session.state == "starting"
                || (session.state == "working" && session.event_at == 0))
    }

    fn attached(&self, session: &Record) -> bool {
        session.host.as_ref().is_some_and(|host| {
            let info = self.sessions.info(host);
            match Life::of(&info) {
                Life::Gone => false,
                Life::Silent => true,
                Life::There => info.is_ok_and(|info| info["attached"] == true),
            }
        })
    }

    fn held(&self, session: &Record, ended: i64) -> bool {
        Self::busy(session, ended) || self.attached(session)
    }

    pub fn blocked(&self, session: &Record, ended: i64) -> Option<&'static str> {
        if session.kind == Kind::Review {
            return if Self::busy(session, ended) || Self::fresh(session, ended) {
                Some("working")
            } else {
                self.attached(session).then_some("open_in_terminal")
            };
        }
        match session.state.as_str() {
            "idle" if !session.line.waits.is_empty() => Some("waits_for_answer"),
            "idle" => self.attached(session).then_some("open_in_terminal"),
            "waits_for_approval" => Some("waits_for_approval"),
            _ => Some("working"),
        }
    }

    pub fn replace(&self, ctx: &mut Ctx, key: &str, id: &str) -> Result<bool, Failure> {
        self.replace_in(&DirectCtx::on(ctx), key, id)
    }

    pub fn replace_in(&self, lane: &impl CtxLane, key: &str, id: &str) -> Result<bool, Failure> {
        let Some(sid) = id.parse().ok() else {
            return Ok(false);
        };
        let found = lane.read(|ctx| {
            let Some(session) = Record::get(ctx.conn, &sid)
                .map_err(refused)?
                .filter(|session| session.pr == key)
            else {
                return Ok::<_, Failure>(None);
            };
            let ended = Self::ended(ctx, key)?.unwrap_or_default();
            Ok(Some((session, ended)))
        })??;
        let Some((session, ended)) = found else {
            return Ok(false);
        };
        if self.blocked(&session, ended).is_some() {
            return Ok(false);
        }
        if !End::of(self.state_dir, self.sessions, self.programs)
            .close_in(&OfCtx(lane), &session)
            .map_err(refused)?
        {
            return Ok(false);
        }
        let short = lane.read(|ctx| crate::short::Kind::of(ctx.conn, key).map(|(k, _)| k.noun))?;
        log::action(&format!(
            "{key}: {id} closed: {}",
            Self::why_closed(session.kind, short)
        ));
        Ok(true)
    }

    fn why_closed(kind: Kind, short: Option<&str>) -> String {
        match (kind, short) {
            (Kind::Review, Some(noun)) => format!("replaced by the {noun}"),
            (Kind::Review, None) => "replaced by a newer review".into(),
            _ => "its job ended, the review starts".into(),
        }
    }

    pub fn holders(&self, ctx: &Ctx, key: &str) -> Result<Vec<Holder>, Failure> {
        let ended = Self::ended(ctx, key)?.unwrap_or_default();
        Ok(Record::holding(
            ctx.conn,
            key,
            &prw_sessions::SessionKey::Empty,
            Kind::Review,
        )
        .map_err(refused)?
        .into_iter()
        .filter_map(|session| self.holder_from(&session, ended))
        .collect())
    }

    pub fn holders_in(&self, lane: &impl CtxLane, key: &str) -> Result<Vec<Holder>, Failure> {
        let (ended, holding) = lane.read(|ctx| {
            let ended = Self::ended(ctx, key)?.unwrap_or_default();
            let holding = Record::holding(
                ctx.conn,
                key,
                &prw_sessions::SessionKey::Empty,
                Kind::Review,
            )
            .map_err(refused)?;
            Ok::<_, Failure>((ended, holding))
        })??;
        Ok(holding
            .iter()
            .filter_map(|session| self.holder_from(session, ended))
            .collect())
    }

    fn holder_from(&self, session: &Record, ended: i64) -> Option<Holder> {
        self.blocked(session, ended).map(|state| Holder {
            kind: session.kind,
            state,
            at: if session.event_at > 0 {
                session.event_at
            } else {
                session.began
            },
            id: session.id.to_string(),
        })
    }

    pub fn at_work(&self, ctx: &Ctx, key: &str, paused: &[String]) -> Result<bool, Failure> {
        Ok(self
            .holders(ctx, key)?
            .iter()
            .any(|holder| holder.at_work() && holder.takes_worker(paused, key)))
    }

    pub fn holder(&self, ctx: &Ctx, key: &str) -> Result<Option<Holder>, Failure> {
        Ok(self.holders(ctx, key)?.into_iter().next())
    }

    pub fn holder_in(&self, lane: &impl CtxLane, key: &str) -> Result<Option<Holder>, Failure> {
        Ok(self.holders_in(lane, key)?.into_iter().next())
    }

    pub fn check(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        self.check_in(&DirectCtx::on(ctx), key)
    }

    pub fn check_in(&self, lane: &impl CtxLane, key: &str) -> Result<(), Failure> {
        let found = lane.read(|ctx| {
            let Some(ended) = Self::ended(ctx, key)? else {
                return Ok::<_, Failure>(None);
            };
            let Some(session) = Record::of_pr(ctx.conn, key)
                .map_err(refused)?
                .filter(|session| session.kind == Kind::Review)
            else {
                return Ok(None);
            };
            if ended < session.began {
                return Ok(None);
            }
            Ok(Some((ended, session)))
        })??;
        let Some((ended, session)) = found else {
            return Ok(());
        };
        if self.held(&session, ended) {
            return Ok(());
        }
        let open_work = lane.read(|ctx| {
            Ok::<_, Failure>(
                !ctx.picture(key)?.mine
                    || !ItemRow::open_findings(ctx, key)?.is_empty()
                    || !Debate::of(key).debating(ctx.conn)?.is_empty(),
            )
        })??;
        if open_work {
            return Ok(());
        }
        End::of(self.state_dir, self.sessions, self.programs)
            .close_in(&OfCtx(lane), &session)
            .map_err(refused)?;
        log::action(&format!("{key}: {} closed: nothing to answer", session.id));
        Ok(())
    }

    fn working(
        live: Vec<Result<Record, UnreadRow>>,
        mut read: Vec<String>,
        paused: &[String],
        holders: impl Fn(&str) -> Result<Vec<Holder>, Failure>,
    ) -> Result<Workers, Failure> {
        let mut unread = Vec::new();
        let mut sessions = Vec::new();
        for row in live {
            match row {
                Ok(session) if !session.pr.is_empty() => sessions.push(session.pr),
                Err(row) if !row.pr.is_empty() => unread.push(row.pr),
                Ok(_) | Err(_) => {}
            }
        }
        for pr in sessions {
            if read.contains(&pr) {
                continue;
            }
            let held = match holders(&pr) {
                Err(_) if unread.contains(&pr) => continue,
                held => held?,
            };
            if held.iter().any(|holder| holder.takes_worker(paused, &pr)) {
                read.push(pr);
            }
        }
        let mut prs = read.clone();
        prs.extend(unread);
        prs.sort();
        prs.dedup();
        Ok(Workers { prs, read })
    }

    pub fn workers(&self, ctx: &Ctx) -> Result<Vec<String>, Failure> {
        let prs = ReviewPass::keys_in(ctx, "running")?;
        let paused = ReviewPass::keys_in(ctx, "paused")?;
        let live = Record::live_rows(ctx.conn).map_err(refused)?;
        Ok(Self::working(live, prs, &paused, |pr| self.holders(ctx, pr))?.prs)
    }

    pub fn workers_in_lane(&self, lane: &impl CtxLane) -> Result<Workers, Failure> {
        let (prs, paused, live) = lane.read(|ctx| {
            let prs = ReviewPass::keys_in(ctx, "running")?;
            let paused = ReviewPass::keys_in(ctx, "paused")?;
            let live = Record::live_rows(ctx.conn).map_err(refused)?;
            Ok::<_, Failure>((prs, paused, live))
        })??;
        Self::working(live, prs, &paused, |pr| self.holders_in(lane, pr))
    }

    pub fn workers_in(&self, ctx: &Ctx, queue: &str) -> Result<Vec<String>, Failure> {
        Ok(self
            .workers(ctx)?
            .into_iter()
            .filter(|key| Start::queue_of(ctx, key) == queue)
            .collect())
    }

    pub fn workers_in_queue_in(
        &self,
        lane: &impl CtxLane,
        queue: &str,
    ) -> Result<Vec<String>, Failure> {
        let working = self.workers_in_lane(lane)?.prs;
        lane.read(|ctx| {
            working
                .into_iter()
                .filter(|key| Start::queue_of(ctx, key) == queue)
                .collect()
        })
    }

    pub fn free(&self, ctx: &Ctx, queue: &str) -> Result<usize, Failure> {
        Ok(
            Rules::at_once(self.state_dir, queue)
                .saturating_sub(self.workers_in(ctx, queue)?.len()),
        )
    }

    pub fn free_in(&self, lane: &impl CtxLane, queue: &str) -> Result<usize, Failure> {
        Ok(Rules::at_once(self.state_dir, queue)
            .saturating_sub(self.workers_in_queue_in(lane, queue)?.len()))
    }

    pub fn run(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let running = ctx.reg.running();
        for row in Record::live_rows(ctx.conn).map_err(refused)? {
            let session = match row {
                Ok(session) => session,
                Err(unread) => {
                    log::action(&unread.to_string());
                    continue;
                }
            };
            let free = !session.pr.is_empty() && !running.contains(&session.pr);
            if session.kind == Kind::Review && free {
                if let Err(why) = self.check(ctx, &session.pr) {
                    log::action(&format!(
                        "{}: its review window could not be checked: {}",
                        session.pr, why.line
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/closes.rs"]
mod tests;
