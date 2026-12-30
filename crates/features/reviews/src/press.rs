use prw_core::config::Settings;
use prw_core::log::OrLog;
#[cfg(test)]
use prw_core::session::Kind;
#[cfg(test)]
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
#[cfg(test)]
use prw_pr::lane::DirectCtx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
#[cfg(test)]
use prw_sessions::record::Record;
#[cfg(test)]
use prw_store::keep;
#[cfg(test)]
use prw_store::pass::PassEvent;
#[cfg(test)]
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::AskFor;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[cfg(test)]
use crate::holds::{Hold, Reason};
#[cfg(test)]
use crate::hung::Hung;
#[cfg(test)]
use crate::lockbody::StopCause;
use crate::parts::ReviewParts;
#[cfg(test)]
use crate::pass::ReviewPass;
use crate::prautoset::PrAutoSet;
#[cfg(test)]
use crate::queue::Entry;
use crate::rules::press::{PressRule, TargetSnap};
#[cfg(test)]
use crate::short;
use crate::start::Start;
#[cfg(test)]
use crate::stops::Stops;
#[cfg(test)]
use crate::time::Day;
use crate::view::View;

mod now;
mod pause;
mod queue;
mod stop;

use now::PressNow;
use pause::PressPause;
use queue::PressQueue;
use stop::PressStop;

pub const REVIEW_STOPPED: &str = "review-stopped";

#[derive(Clone, Default, Deserialize, Serialize)]
struct StoppedNote {
    head: String,
    claude: String,
}

#[derive(Debug)]
pub struct Said {
    pub ok: bool,
    pub message: String,
    pub extra: Value,
}

impl Said {
    pub(crate) fn new(ok: bool, message: impl Into<String>) -> Said {
        Said {
            ok,
            message: message.into(),
            extra: json!({}),
        }
    }

    pub(crate) fn no(message: impl Into<String>) -> Said {
        Self::new(false, message)
    }
}

pub(crate) struct NamedPr {
    pub(crate) key: String,
    pub(crate) toast: String,
}

struct Target {
    key: String,
    toast: String,
    picture: Picture,
}

pub struct Press<'a> {
    start: Start<'a>,
}

impl<'a> Press<'a> {
    pub fn of(parts: ReviewParts<'a>) -> Self {
        Self {
            start: Start::of(parts),
        }
    }

    pub fn quiet(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let NamedPr { key, toast } = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let moved = PullRequest::load(ctx, &key).and_then(|pr| pr.move_to_quiet(ctx));
        match moved {
            Ok(_) => Said::new(true, format!("{toast}: moved to Not reviewed")),
            Err(why) => Self::failed(&toast, why.line),
        }
    }

    pub(crate) fn named(state_dir: &StateDir, pr: &PrKey) -> Result<NamedPr, Said> {
        let ok = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .is_some()
            && pr.number().get() > 0;
        PressRule::decide_target(
            &TargetSnap {
                repo_and_number_ok: ok,
                open: true,
                draft: false,
            },
            true,
            "",
        )?;
        Ok(NamedPr {
            key: pr.to_string(),
            toast: pr.shown(),
        })
    }

    fn not_known_closed(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<NamedPr, Said> {
        let on = Self::named(state_dir, pr)?;
        let open = PullRequest::read(ctx, &on.key)
            .map_or(true, |row| row.is_some_and(|row| row.is_open()));
        let (draft, mine) = ctx.picture(&on.key).map_or((false, false), |picture| {
            (picture.flags.draft, picture.mine)
        });
        PressRule::decide_target(
            &TargetSnap {
                repo_and_number_ok: true,
                open,
                draft,
            },
            mine,
            &on.toast,
        )?;
        Ok(on)
    }

    fn target(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<Target, Said> {
        let NamedPr { key, toast } = Self::not_known_closed(ctx, state_dir, pr)?;
        let read = PullRequest::read(ctx, &key).and_then(|_| ctx.picture(&key));
        match read {
            Ok(picture) => Ok(Target {
                key,
                toast,
                picture,
            }),
            Err(why) => Err(Self::failed(&toast, why.line)),
        }
    }

    fn failed(toast: &str, why: impl std::fmt::Display) -> Said {
        let why = why.to_string();
        let mut said = Said::no(format!("{toast}: {why}"));
        said.extra = json!({"line": why});
        said
    }

    pub fn auto_in(&self, lane: &impl CtxLane, pr: &PrKey, on: bool) -> Said {
        let state_dir = self.start.parts.state_dir;
        let (dir_c, pr_c) = (state_dir.clone(), pr.clone());
        let saved = lane.write(move |ctx| -> Result<Target, Said> {
            let at = Self::target(ctx, &dir_c, &pr_c)?;
            let one = PrAutoSet {
                key: &at.key,
                author: &at.picture.author,
                mine: at.picture.mine,
            };
            one.set(ctx, &dir_c, on)
                .map_err(|why| Self::failed(&at.toast, why.line))?;
            Ok(at)
        });
        let at = match saved {
            Ok(Ok(at)) => at,
            Ok(Err(said)) => return said,
            Err(why) => return Said::no(why.line),
        };
        if let Err(why) = View::write_in(lane, state_dir, &self.start.close()) {
            return Self::failed(&at.toast, why.line);
        }
        let words = PressRule::auto_message(on);
        Said::new(true, format!("{}: {words}", at.toast))
    }

    fn now_ctl(&self) -> PressNow<'_> {
        PressNow::of(self)
    }

    fn pause_ctl(&self) -> PressPause<'_> {
        PressPause::of(self)
    }

    fn queue_ctl(&self) -> PressQueue<'_> {
        PressQueue::of(self)
    }

    fn stop_ctl(&self) -> PressStop<'_> {
        PressStop::of(self)
    }

    pub fn now_with(&self, ctx: &mut Ctx, pr: &PrKey, auto: bool, ask: AskFor) -> Said {
        self.now_ctl().now_with(ctx, pr, auto, ask)
    }

    pub fn now_with_in(&self, lane: &impl CtxLane, pr: &PrKey, auto: bool, ask: AskFor) -> Said {
        self.now_ctl().now_with_in(lane, pr, auto, ask)
    }

    #[cfg(test)]
    fn ask_for(ctx: &mut Ctx, key: &str, picture: &Picture, ask: AskFor) -> Result<(), Failure> {
        PressNow::ask_for(ctx, key, picture, ask)
    }

    #[cfg(test)]
    fn front_in(&self, lane: &impl CtxLane, key: &str, toast: &str) -> Said {
        self.now_ctl().front_in(lane, key, toast)
    }

    pub fn busy_in(&self, lane: &impl CtxLane, pr: &PrKey, how: &str, always: bool) -> Said {
        self.now_ctl().busy_in(lane, pr, how, always)
    }

    pub fn pause_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        self.pause_ctl().pause_in(lane, pr)
    }

    pub fn resume_in(&self, lane: &impl CtxLane, pr: &PrKey, force: bool) -> Said {
        self.pause_ctl().resume_in(lane, pr, force)
    }

    pub fn order(&self, ctx: &mut Ctx, keys: &[&str], reset: bool, moved: Option<&str>) -> Said {
        self.queue_ctl().order(ctx, keys, reset, moved)
    }

    pub fn order_in(
        &self,
        lane: &impl CtxLane,
        keys: &[&str],
        reset: bool,
        moved: Option<&str>,
    ) -> Said {
        self.queue_ctl().order_in(lane, keys, reset, moved)
    }

    pub fn listed(&self, ctx: &Ctx) -> Vec<String> {
        self.queue_ctl().listed(ctx)
    }

    pub fn at_once_in(&self, lane: &impl CtxLane, queue: &str, n: Option<u64>, ack: bool) -> Said {
        self.queue_ctl().at_once_in(lane, queue, n, ack)
    }

    pub fn stop(&self, ctx: &mut Ctx, pr: &PrKey) -> Said {
        self.stop_ctl().stop(ctx, pr)
    }

    pub fn stop_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        self.stop_ctl().stop_in(lane, pr)
    }

    pub fn close_in(&self, lane: &impl CtxLane, pr: &PrKey) -> Said {
        self.stop_ctl().close_in(lane, pr)
    }

    fn next_and_write_in(&self, lane: &impl CtxLane) {
        let close = self.start.close();
        self.start
            .next_in(lane)
            .and_then(|()| View::write_in(lane, self.start.parts.state_dir, &close))
            .or_log("next review pass");
    }
}

#[cfg(test)]
#[path = "tests/press.rs"]
mod tests;
