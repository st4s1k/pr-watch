use prw_core::config::Settings;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_sessions::{end::End, lane::OfCtx, pulse::Pulse, record::Record};
use prw_store::door;
use prw_store::pass::{def as pass_def, Pass, PassEvent};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::claim::Claim;
use crate::holds::Hold;
use crate::lock::Lock;
use crate::lockbody::StopCause;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::stops::Stops;

enum OwnedWho {
    You,
    App,
    Check,
    Session(String),
}

impl OwnedWho {
    fn of(who: Who<'_>) -> Self {
        match who {
            Who::You => Self::You,
            Who::App => Self::App,
            Who::Check => Self::Check,
            Who::Session(id) => Self::Session(id.to_string()),
        }
    }

    fn as_who(&self) -> Who<'_> {
        match self {
            Self::You => Who::You,
            Self::App => Who::App,
            Self::Check => Who::Check,
            Self::Session(id) => Who::Session(id),
        }
    }
}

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
                let retried = self.end_running(ctx, &key, PassEvent::Hung, Who::App, cause)?;
                if retried {
                    if late && !idle {
                        Lock::record_stop(ctx.conn, &key, StopCause::TimeLimitRetry)?;
                    }
                    continue;
                }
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
    ) -> Result<bool, Failure> {
        self.end_running_in(&DirectCtx::on(ctx), key, event, who, cause, None)
    }

    pub(crate) fn end_session(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let session = ReviewPass::of(key)
            .session(ctx)?
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .filter(|session| session.state != "ended");
        if let Some(session) = session {
            self.close_session_in(&DirectCtx::on(ctx), &session)?;
        }
        Ok(())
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
        who: Who,
        cause: StopCause,
        version: Option<i64>,
    ) -> Result<bool, Failure> {
        let key_s = key.to_string();
        let session = lane.write(move |ctx| {
            if let Some(expected) = version {
                ReviewPass::of(&key_s).assert_version(ctx, expected)?;
            }
            Lock::record_stop(ctx.conn, &key_s, cause)?;
            Ok::<_, Failure>(
                ReviewPass::of(&key_s)
                    .session(ctx)?
                    .and_then(|id| id.parse().ok())
                    .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
                    .filter(|session| session.state != "ended"),
            )
        })??;
        if let Some(session) = session {
            self.close_session_in(lane, &session)?;
        }
        let (key_s, owned_who) = (key.to_string(), OwnedWho::of(who));
        lane.write(move |ctx| {
            if let Some(expected) = version {
                ReviewPass::of(&key_s).assert_version(ctx, expected)?;
            }
            ReviewPass::of(&key_s).advance(ctx, event, owned_who.as_who())?;
            Stops::record(ctx, &key_s, cause)
        })?
    }
}

#[cfg(test)]
#[path = "tests/hung.rs"]
mod tests;
