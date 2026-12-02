use prw_core::config::Settings;
use prw_core::door;
use prw_core::keep;
use prw_core::pass::{def as pass_def, Pass, PassEvent};
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::{usage, Failure};
use prw_pr::engine::Ctx;
use prw_sessions::{end::End, pulse::Pulse, record::Record};

use crate::act::Act;
use crate::claim::Claim;
use crate::holds::Hold;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::runs::Runs;
use crate::short::Kind;

const LIMIT_STOP: &str = "pass-limit";

pub struct Hung;

impl Hung {
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let (running, settings) = (pass_def(Pass::Running), Settings::of(state_dir));
        for key in ReviewPass::keys_in(ctx, "running")? {
            let Some(kept) = door::Kept::read(ctx.conn, pass::PASS, &key)? else {
                continue;
            };
            let idle = ReviewPass::of(&key)
                .session(ctx)?
                .and_then(|id| Record::get(ctx.conn, &id).ok().flatten())
                .is_some_and(|session| {
                    session.state == "idle" && !Pulse::holds(ctx.conn, &session, ctx.now)
                });
            let late = running.overdue(kept.since, ctx.now, &settings);
            if idle || late {
                Self::end_running(ctx, state_dir, &key, PassEvent::Hung, Who::App)?;
                let head = Self::ended_head(ctx, &key)?;
                if late
                    && !idle
                    && Kind::of(ctx.conn, &key).is_none()
                    && Self::try_again(ctx, &key, &head)?
                {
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
            None => ctx.picture(key)?.head,
        })
    }

    pub fn end_running(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        event: PassEvent,
        who: Who,
    ) -> Result<(), Failure> {
        Self::end_session(ctx, state_dir, key)?;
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

    fn end_session(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
        let session = ReviewPass::of(key)
            .session(ctx)?
            .and_then(|id| Record::get(ctx.conn, &id).ok().flatten())
            .filter(|session| session.state != "ended");
        if let Some(session) = session {
            End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
                .close(ctx.conn, &session)
                .map_err(usage)?;
            for held in Claim::of_session(ctx.conn, &session.id)? {
                Claim::release(ctx.conn, &held, &session.id)?;
            }
        }
        Ok(())
    }
}
