use prw_core::config::Settings;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_sessions::{end::End, pulse::Pulse, record::Record};
use prw_store::door;
use prw_store::keep;
use prw_store::pass::{def as pass_def, Pass, PassEvent};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::act::Act;
use crate::claim::Claim;
use crate::holds::Hold;
use crate::lock::Lock;
use crate::lockbody::StopCause;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::runs::Runs;
use crate::short::Kind;

const LIMIT_STOP: &str = "pass-limit";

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
        for key in ReviewPass::keys_in(ctx, "running")? {
            let Some(kept) = door::Kept::read(ctx.conn, pass::PASS, &key)? else {
                continue;
            };
            let idle = ReviewPass::of(&key)
                .session(ctx)?
                .and_then(|id| id.parse().ok())
                .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
                .is_some_and(|session| {
                    session.state == "idle" && !Pulse::holds(ctx.conn, &session, ctx.now)
                });
            let late = running.overdue(kept.since, ctx.now, &settings);
            if idle || late {
                let cause = if idle {
                    StopCause::NoAnswer
                } else {
                    StopCause::TimeLimitFinal
                };
                self.end_running(ctx, &key, PassEvent::Hung, Who::App, cause)?;
                let head = Self::ended_head(ctx, &key)?;
                if late
                    && !idle
                    && Kind::of(ctx.conn, &key).is_none()
                    && Self::try_again(ctx, &key, &head)?
                {
                    Lock::record_stop(ctx.conn, &key, StopCause::TimeLimitRetry)?;
                    continue;
                }
                ReviewPass::of(&key).ended_on(ctx, &head)?;
                Entry::del(ctx.conn, &key)?;
                Hold::clear(ctx.conn, &key)?;
            }
        }
        Ok(())
    }

    pub(crate) fn ended_head(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        Ok(match ReviewPass::of(key).head_read(ctx)? {
            Some(head) => head,
            None => ctx.picture(key)?.head_str().to_string(),
        })
    }

    pub fn end_running(
        &self,
        ctx: &mut Ctx,
        key: &str,
        event: PassEvent,
        who: Who,
        cause: StopCause,
    ) -> Result<(), Failure> {
        Lock::record_stop(ctx.conn, key, cause)?;
        self.end_session(ctx, key)?;
        ReviewPass::of(key).advance(ctx, event, who)?;
        let mine = ctx.picture(key).is_ok_and(|picture| picture.mine);
        Runs::stopped(ctx, key, mine);
        Ok(())
    }

    fn try_again(ctx: &mut Ctx, key: &str, head: &str) -> Result<bool, Failure> {
        if keep::Keep::on(ctx.conn)
            .note_get(LIMIT_STOP, key)?
            .as_deref()
            == Some(head)
            || !Act::reviewable(ctx, key)
        {
            return Ok(false);
        }
        keep::Keep::on(ctx.conn).note_put(LIMIT_STOP, key, head)?;
        ReviewPass::of(key).queue(ctx)?;
        let lines = ctx.picture(key).map_or(0, |picture| picture.size);
        let entry = Entry {
            at: ctx.now,
            lines,
            retry: true,
            ..Entry::default()
        };
        entry.put(ctx.conn, key)?;
        Ok(true)
    }

    fn end_session(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let session = ReviewPass::of(key)
            .session(ctx)?
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .filter(|session| session.state != "ended");
        if let Some(session) = session {
            End::of(self.state_dir, self.sessions, self.programs, None)
                .close(ctx.conn, &session)
                .map_err(usage)?;
            for held in Claim::of_session(ctx.conn, session.id.as_str())? {
                Claim::release(ctx.conn, &held, session.id.as_str())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/hung.rs"]
mod tests;
