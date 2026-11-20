//! A pass that hangs: its session went idle with the pass still Running, or the pass ran past its time limit
//! (`auto_review.session_minutes`) with no word from its session. The app ends it, which frees its worker.

use prw_core::config::Settings;
use prw_core::door;
use prw_core::keep;
use prw_core::pass::{def as pass_def, Pass, PassEvent};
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

/// The head a pass was stopped on at its time limit: the first such stop is tried once more.
const LIMIT_STOP: &str = "pass-limit";

/// A pass that hangs and what ends it.
pub struct Hung;

impl Hung {
    /// Ends each Running pass whose session is idle or whose time is up.
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        // the table's limit for a running pass is the setting's minutes: Health's Late line and this end share it
        let (running, settings) = (pass_def(Pass::Running), Settings::of(state_dir));
        for key in ReviewPass::keys_in(ctx, "running")? {
            let Some(kept) = door::Kept::read(ctx.conn, pass::PASS, &key)? else {
                continue;
            };
            // an idle session the watch has not yet looked at keeps its pass: a message may still come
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

    /// Ends the pass of `key` (Running, Paused or Ending) by `move_by` (event, who): its session closes and its claim goes, its
    /// run so far is saved, its worker is free. Works whatever its PR's state.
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

    /// The first stop at the time limit for this head queues the pass once more, last in line; true when it did.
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
            End::of(state_dir)
                .close(ctx.conn, &session)
                .map_err(usage)?;
            // a later pass is a new session: it takes the PR at once, not after the claim goes stale
            for held in Claim::of_session(ctx.conn, &session.id)? {
                Claim::release(ctx.conn, &held, &session.id)?;
            }
        }
        Ok(())
    }
}
