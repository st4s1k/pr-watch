use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::claim::Claim;
use crate::goeson::GoesOn;
use crate::holds::{Hold, Reason};
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::start::Start;
use crate::startfault::StartFault;
use crate::stops::Stops;
use crate::view::View;

use super::{NamedPr, Press, Said, StoppedNote, Target, REVIEW_STOPPED};

enum Resumable {
    Paused(NamedPr),
    Stopped(Box<Target>, StoppedNote),
}

pub(super) struct PressPause<'a> {
    press: &'a Press<'a>,
}

impl<'a> PressPause<'a> {
    pub(super) fn of(press: &'a Press<'a>) -> Self {
        Self { press }
    }

    pub(super) fn pause_it_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        sent_first: Option<&str>,
    ) -> Result<(), Failure> {
        let (key_s, sent) = (key.to_string(), sent_first.map(String::from));
        lane.write(move |ctx| -> Result<(), Failure> {
            let pass = ReviewPass::of(&key_s);
            if let Some(sent) = &sent {
                StartFault::forget(ctx.conn, sent)?;
            }
            let goes_on = sent.map_or(GoesOn::AfterNextEnd, GoesOn::After);
            pass.advance(ctx, PassEvent::Pause, Who::You)?;
            pass.resume_next(ctx, Some(&goes_on))?;
            Hold::put(
                ctx.conn,
                &key_s,
                vec![Hold {
                    reason: Reason::Pause,
                    since: ctx.now,
                    until: None,
                    limit: None,
                }],
            )
        })??;
        self.press.start.escape_in(lane, key);
        Ok(())
    }

    fn let_next_go_first_in(&self, lane: &impl CtxLane, key: &str) -> Result<(), Failure> {
        let queue = lane.read(|ctx| Start::queue_of(ctx, key))?;
        let Some(next) = self.press.start.next_due_in(lane, queue)? else {
            return Ok(());
        };
        let key_s = key.to_string();
        lane.write(move |ctx| {
            let pass = ReviewPass::of(&key_s);
            if pass.goes_on(ctx)? == Some(GoesOn::AfterNextEnd) {
                pass.resume_next(ctx, Some(&GoesOn::After(next)))?;
            }
            Ok(())
        })?
    }

    pub(super) fn pause_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let read = lane.read(|ctx| -> Result<NamedPr, Said> {
            let on = Press::not_known_closed(ctx, state_dir, pr)?;
            if ReviewPass::of(&on.key).state(ctx).ok().flatten().as_deref() != Some("running") {
                return Err(Press::failed(&on.toast, "no review runs to pause"));
            }
            if let Some(id) = ReviewPass::of(&on.key).session(ctx).ok().flatten() {
                if keep::Keep::on(ctx.conn).session_asks(&id).unwrap_or(false) {
                    return Err(Press::failed(
                        &on.toast,
                        "it waits at a question: answer it first",
                    ));
                }
            }
            Ok(on)
        });
        let on = match read {
            Ok(Ok(on)) => on,
            Ok(Err(said)) => return said,
            Err(why) => return Press::failed(&pr.shown(), why.line),
        };
        if let Err(why) = self.pause_it_in(lane, &on.key, None) {
            return Press::failed(&on.toast, why.line);
        }
        self.let_next_go_first_in(lane, &on.key)
            .or_log("the review a paused one waits for");
        self.press.next_and_write_in(lane);
        Said::new(
            true,
            format!("{}: paused · goes on next, in its own session", on.toast),
        )
    }

    pub(super) fn resume_in(&self, lane: &impl CtxLane, pr: &PrKey, force: bool) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let read = lane.read(|ctx| -> Result<_, Said> {
            let on = Press::not_known_closed(ctx, state_dir, pr)?;
            let pass = ReviewPass::of(&on.key);
            let version = pass.version(ctx).unwrap_or(0);
            let queue = Start::queue_of(ctx, &on.key);
            if pass.state(ctx).ok().flatten().as_deref() == Some("paused") {
                return Ok((Resumable::Paused(on), queue, version));
            }
            let Some(saved) = keep::Keep::on(ctx.conn)
                .note_get(REVIEW_STOPPED, &on.key)
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<StoppedNote>(&raw).ok())
            else {
                return Err(Press::failed(&on.toast, "no review is paused"));
            };
            let on = Press::target(ctx, state_dir, pr)?;
            if !force {
                if let Some(sub) = Self::claim_or_lock_warning(ctx, &on) {
                    let title = format!("Resume {}?", on.toast);
                    return Err(Said {
                        ok: false,
                        message: format!("{}: {sub}", on.toast),
                        extra: json!({"ask": {"title": title, "sub": sub, "yes": "Resume anyway"}}),
                    });
                }
            }
            Ok((Resumable::Stopped(Box::new(on), saved), queue, version))
        });
        let (found, queue, version) = match read {
            Ok(Ok(found)) => found,
            Ok(Err(said)) => return said,
            Err(why) => return Press::failed(&pr.shown(), why.line),
        };
        match found {
            Resumable::Paused(on) => self.resume_paused_in(lane, &on, queue, version),
            Resumable::Stopped(on, saved) => {
                self.resume_stopped_in(lane, &on, saved, queue, version)
            }
        }
    }

    fn resume_paused_in(
        &self,
        lane: &impl CtxLane,
        on: &NamedPr,
        queue: &str,
        version: i64,
    ) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let close = self.press.start.close();
        let free = close.free_in(lane, queue).unwrap_or(0) > 0;
        let done = if free {
            self.press.start.resume_in(lane, &on.key, Some(version))
        } else {
            let key_s = on.key.clone();
            lane.write(move |ctx| -> Result<(), Failure> {
                let pass = ReviewPass::of(&key_s);
                pass.assert_version(ctx, version)?;
                pass.resume_next(ctx, Some(&GoesOn::First))
            })
            .and_then(|res| res)
        };
        if let Err(why) = done {
            return Press::failed(&on.toast, why.line);
        }
        View::write_in(lane, state_dir, &close).or_log("review view");
        if free {
            Said::new(true, format!("{}: goes on", on.toast))
        } else {
            Said::new(
                true,
                format!("{}: goes on first at the next free worker", on.toast),
            )
        }
    }

    fn resume_stopped_in(
        &self,
        lane: &impl CtxLane,
        on: &Target,
        saved: StoppedNote,
        queue: &str,
        version: i64,
    ) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let close = self.press.start.close();
        let same_head = on.picture.head_str() == saved.head && !saved.claude.is_empty();
        let free = close.free_in(lane, queue).unwrap_or(0) > 0;
        let (key_s, head_s, size) = (
            on.key.clone(),
            on.picture.head_str().to_string(),
            on.picture.size,
        );
        let resume_head = if same_head { saved.head } else { String::new() };
        let queued = lane.write(move |ctx| -> Result<(), Failure> {
            let pass = ReviewPass::of(&key_s);
            pass.assert_version(ctx, version)?;
            pass.queue(ctx)?;
            let entry = Entry {
                at: ctx.now,
                lines: size,
                head: head_s,
                resume_head,
                asked: Entry::next_ask(ctx.conn).ok(),
                ..Entry::default()
            };
            if let Err(why) = entry.put(ctx.conn, &key_s) {
                Self::rollback_resume(ctx, &key_s);
                return Err(why);
            }
            Ok(())
        });
        if let Err(why) = queued.and_then(|res| res) {
            return Press::failed(&on.toast, why.line);
        }
        let key_s = on.key.clone();
        if !free {
            lane.write(move |ctx| Self::lift_stop(ctx, &key_s))
                .or_log("lift review stop");
            View::write_in(lane, state_dir, &close).or_log("review view");
            return Said::new(
                true,
                format!("{}: queued to resume at the next free worker", on.toast),
            );
        }
        let started = if same_head {
            self.press.start.begin_resuming_in(lane, &on.key)
        } else {
            self.press.start.begin_in(lane, &on.key)
        };
        let said = match started {
            Ok(Some(_)) => {
                lane.write(move |ctx| Self::lift_stop(ctx, &key_s))
                    .or_log("lift review stop");
                if same_head {
                    Said::new(
                        true,
                        format!("{}: resumed in the same conversation", on.toast),
                    )
                } else {
                    Said::new(
                        true,
                        format!("{}: head moved, started a new pass", on.toast),
                    )
                }
            }
            Ok(None) => {
                lane.write(move |ctx| Self::rollback_resume(ctx, &key_s))
                    .or_log("rollback review resume");
                Press::failed(&on.toast, "not started")
            }
            Err(why) => {
                lane.write(move |ctx| Self::rollback_resume(ctx, &key_s))
                    .or_log("rollback review resume");
                Press::failed(&on.toast, why.to_string())
            }
        };
        View::write_in(lane, state_dir, &close).or_log("review view");
        said
    }

    fn lift_stop(ctx: &Ctx, key: &str) {
        Stops::clear(ctx.conn, key).or_log("clear stops");
        keep::Keep::on(ctx.conn)
            .note_del(REVIEW_STOPPED, key)
            .or_log("review stopped note");
    }

    fn rollback_resume(ctx: &mut Ctx, key: &str) {
        if ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("queued") {
            ReviewPass::of(key)
                .advance(ctx, PassEvent::Drop, Who::App)
                .or_log("rollback review pass");
        }
        Entry::del(ctx.conn, key).or_log("rollback review entry");
    }

    fn claim_or_lock_warning(ctx: &Ctx, on: &Target) -> Option<String> {
        if let Ok(Some(claim)) = Claim::held(ctx.conn, &on.key, ctx.now) {
            return Some(format!(
                "Session {} claimed this PR. Resume anyway?",
                claim.session
            ));
        }
        on.picture
            .reviews
            .iter()
            .rfind(|rev| !rev.mine && rev.state == "CHANGES_REQUESTED" && rev.lock.is_some())
            .map(|rev| format!("{} holds a review lock on GitHub. Resume anyway?", rev.by))
    }
}
