use prw_core::config::Settings;
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::{StateDef, Who};
use prw_errors::Report;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_sessions::{end::End, lane::OfCtx, pulse::Pulse, record::Record};
use prw_store::door;
use prw_store::pass::{def as pass_def, Pass, PassEvent};
use prw_types::failure::{refused, usage, Failure};
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use crate::claim::Claim;
use crate::holds::Hold;
use crate::lock::Lock;
use crate::lockbody::StopCause;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::stops::Stops;

pub struct Hung<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
}

impl<'a> Hung<'a> {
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

    pub fn run(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let (running, settings) = (pass_def(Pass::Running), Settings::of(self.state_dir));
        for key in ReviewPass::free_in(ctx, "running")? {
            if let Err(why) = self.run_one(ctx, &key, &running, &settings) {
                log::action(&format!(
                    "{key}: the hung check could not end its review: {}",
                    why.line
                ));
            }
        }
        Ok(())
    }

    fn run_one(
        &self,
        ctx: &mut Ctx,
        key: &str,
        running: &StateDef,
        settings: &Settings,
    ) -> Result<(), Failure> {
        let Some(kept) = door::Kept::read(ctx.conn, pass::PASS, key)? else {
            return Ok(());
        };
        let late = running.overdue(kept.since, ctx.now, settings);
        let id = ReviewPass::of(key).session(ctx)?.unwrap_or_default();
        let idle = match Self::read_session(ctx, &id) {
            Ok(session) => session.is_some_and(|session| {
                session.state == "idle" && !Pulse::holds(ctx.conn, &session, ctx.now)
            }),
            Err(why) if Self::twice_late(running, kept.since, ctx.now, settings) => {
                return self.end_unread(ctx, key, &why);
            }
            Err(why) if late => {
                log::action(&format!(
                    "{key}: its review session could not be read: {}; it ends at twice its time limit",
                    why.line
                ));
                return Ok(());
            }
            Err(_) => false,
        };
        if idle || late {
            let cause = if idle {
                StopCause::NoAnswer
            } else {
                StopCause::TimeLimitFinal
            };
            let retried = self.end_running(ctx, key, PassEvent::Hung, Who::App, cause)?;
            Self::after_end(ctx, key, retried, late && !idle)?;
        }
        Ok(())
    }

    pub(crate) fn twice_late(
        running: &StateDef,
        since: i64,
        now: i64,
        settings: &Settings,
    ) -> bool {
        running
            .minutes(settings)
            .is_some_and(|minutes| uncounted::awake(since, now) > 2 * i64::from(minutes) * 60)
    }

    fn after_end(ctx: &mut Ctx, key: &str, retried: bool, time_limit: bool) -> Result<(), Failure> {
        if retried {
            if time_limit {
                Lock::record_stop(ctx.conn, key, StopCause::TimeLimitRetry)?;
            }
            return Ok(());
        }
        Entry::del(ctx.conn, key)?;
        Hold::clear(ctx.conn, key)
    }

    fn end_unread(&self, ctx: &mut Ctx, key: &str, why: &Failure) -> Result<(), Failure> {
        let key_s = key.to_string();
        let cause = StopCause::TimeLimitFinal;
        let retried = DirectCtx::on(ctx).write(move |ctx| {
            let id = ReviewPass::of(&key_s).session(ctx)?.unwrap_or_default();
            let retried = Self::stop_pass(ctx, &key_s, PassEvent::Hung, Who::App, cause)?;
            Claim::release(ctx.conn, &key_s, &id)?;
            Ok::<_, Failure>(retried)
        })??;
        Self::after_end(ctx, key, retried, true)?;
        self.report_unread(key, "its review ended", why);
        Ok(())
    }

    pub(crate) fn report_unread(&self, key: &str, what: &str, why: &Failure) {
        let mut error = Report::new(
            &format!("hung:{key}:session"),
            "warning",
            &format!(
                "{key}: {what} at twice its time limit, but its session could not be read, so it may still run"
            ),
        );
        error.detail = Some(why.line.clone());
        error.fix_hint =
            Some("Look for the session in Sessions and end it if it still runs.".into());
        error.send(self.state_dir);
    }

    fn stop_pass(
        ctx: &mut Ctx,
        key: &str,
        event: PassEvent,
        who: Who<'static>,
        cause: StopCause,
    ) -> Result<bool, Failure> {
        Lock::record_stop(ctx.conn, key, cause)?;
        ReviewPass::of(key).advance(ctx, event, who)?;
        Stops::record(ctx, key, cause)
    }

    pub(crate) fn ended_head(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        Ok(match ReviewPass::of(key).head_read(ctx)? {
            Some(head) => head,
            None => ctx.picture(key)?.head_str().to_string(),
        })
    }

    pub(crate) fn end_with_pr(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let retried = self.end_running(ctx, key, PassEvent::Hung, Who::App, StopCause::PrOver)?;
        Self::after_end(ctx, key, retried, false)
    }

    pub fn end_running(
        &self,
        ctx: &mut Ctx,
        key: &str,
        event: PassEvent,
        who: Who<'static>,
        cause: StopCause,
    ) -> Result<bool, Failure> {
        self.end_running_in(&DirectCtx::on(ctx), key, event, who, cause, None)
    }

    pub(crate) fn end_session(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let id = ReviewPass::of(key).session(ctx)?.unwrap_or_default();
        let session = Self::read_session(ctx, &id)?.filter(|session| session.state != "ended");
        if let Some(session) = session {
            self.close_session_in(&DirectCtx::on(ctx), &session)?;
        }
        Ok(())
    }

    pub(crate) fn read_session(ctx: &Ctx, id: &str) -> Result<Option<Record>, Failure> {
        match id.parse() {
            Ok(sid) => Record::get(ctx.conn, &sid).map_err(refused),
            Err(_) => Ok(None),
        }
    }

    fn close_session_in(&self, lane: &impl CtxLane, session: &Record) -> Result<(), Failure> {
        End::of(self.state_dir, self.sessions, self.programs)
            .close_in(&OfCtx(lane), session)
            .map_err(usage)?;
        let sid_s = session.id.to_string();
        lane.write(move |ctx| {
            for held in Claim::of_session(ctx.conn, &sid_s)? {
                Claim::release(ctx.conn, &held, &sid_s)?;
            }
            Ok::<_, Failure>(())
        })??;
        Ok(())
    }

    pub fn end_running_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        event: PassEvent,
        who: Who<'static>,
        cause: StopCause,
        version: Option<i64>,
    ) -> Result<bool, Failure> {
        let key_s = key.to_string();
        let (retried, session) = lane.write(move |ctx| {
            let pass = ReviewPass::of(&key_s);
            if let Some(expected) = version {
                pass.assert_version(ctx, expected)?;
            }
            let id = pass.session(ctx)?.unwrap_or_default();
            let session = Self::read_session(ctx, &id)?.filter(|session| session.state != "ended");
            let retried = Self::stop_pass(ctx, &key_s, event, who, cause)?;
            Claim::release(ctx.conn, &key_s, &id)?;
            Ok::<_, Failure>((retried, session))
        })??;
        if let Some(session) = session {
            self.close_session_in(lane, &session)?;
        }
        Ok(retried)
    }
}

#[cfg(test)]
#[path = "tests/hung.rs"]
mod tests;
