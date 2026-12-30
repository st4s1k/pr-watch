use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::AskFor;
use serde_json::{json, Value};

use crate::act::Act;
use crate::holds::{Hold, Reason};
use crate::mine::PrivateReview;
use crate::pass::ReviewPass;
use crate::queue::{Entry, Reads};
use crate::reviewrules::{self, Rules};
use crate::rules::press::{BusyFrontChoice, PressRule};
use crate::start::{Start, MINE};
use crate::stops::Stops;
use crate::time::Day;
use crate::view::View;
use crate::{pass, short, Error};

use super::queue::PressQueue;
use super::{Press, Said, Target};

pub(super) struct PressNow<'a> {
    press: &'a Press<'a>,
}

impl<'a> PressNow<'a> {
    pub(super) fn of(press: &'a Press<'a>) -> Self {
        Self { press }
    }

    pub(super) fn now_with(&self, ctx: &mut Ctx, pr: &PrKey, auto: bool, ask: AskFor) -> Said {
        self.now_with_in(&DirectCtx::on(ctx), pr, auto, ask)
    }

    pub(super) fn now_with_in(
        &self,
        lane: &impl CtxLane,
        pr: &PrKey,
        auto: bool,
        ask: AskFor,
    ) -> Said {
        if auto {
            let said = self.press.auto_in(lane, pr, true);
            if !said.ok {
                return said;
            }
        }
        self.now_in(lane, pr, ask)
    }

    pub(super) fn now_in(&self, lane: &impl CtxLane, pr: &PrKey, ask: AskFor) -> Said {
        let (dir_c, pr_c) = (self.press.start.parts.state_dir.clone(), pr.clone());
        let prepared = lane.write(move |ctx| Self::prepare_now(ctx, &dir_c, &pr_c, ask));
        let on = match prepared {
            Ok(Ok(on)) => on,
            Ok(Err(said)) => return said,
            Err(why) => return Press::failed(&pr.shown(), why.line),
        };
        if let Err(why) = self.press.start.ready_by_hand_in(lane, pr) {
            View::write_in(
                lane,
                self.press.start.parts.state_dir,
                &self.press.start.close(),
            )
            .or_log("review view");
            return Press::failed(&on.toast, why);
        }
        match self.press.start.next_in(lane) {
            Ok(()) => self.front_in(lane, &on.key, &on.toast),
            Err(why) => Press::failed(&on.toast, why.line),
        }
    }

    fn prepare_now(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        ask: AskFor,
    ) -> Result<Target, Said> {
        let on = Press::target(ctx, state_dir, pr)?;
        let (key, toast) = (&on.key, &on.toast);
        let rules = Rules::read(state_dir);
        match ReviewPass::of(key).state(ctx) {
            Ok(Some(state)) if state == "running" => {
                return Err(Press::failed(toast, "its review runs now"))
            }
            Ok(Some(state)) if state == "ending" => {
                return Err(Press::failed(
                    toast,
                    "its review is posting its end: Stop ends it",
                ))
            }
            Ok(Some(state)) if state == "paused" => {
                return Err(Press::failed(toast, "its review is paused: Resume it"))
            }
            Err(why) => return Err(Press::failed(toast, why.line)),
            _ => {}
        }
        if let Some(why) = rules.too_big(on.picture.size) {
            return Err(Press::failed(toast, why));
        }
        match (rules.max_per_day, Day::started(ctx.conn, ctx.now)) {
            (Some(max), Ok(today)) if today >= max => {
                let until = clock::when(Day::midnight(ctx.now), ctx.now);
                return Err(Press::failed(
                    toast,
                    format!("the limit of {max} a day is reached until {until}"),
                ));
            }
            (_, Err(why)) => return Err(Press::failed(toast, why.line)),
            _ => {}
        }
        Stops::clear(ctx.conn, key).or_log("clear stops");
        keep::Keep::on(ctx.conn)
            .note_del(crate::start::REVIEW_GATE, key)
            .or_log("clear review gate");
        if let Ok(pr) = PullRequest::load(ctx, key) {
            if pr.is_held() {
                if let Err(why) =
                    pr.release_held(ctx, Who::You, "Review now on a PR in Not reviewed")
                {
                    return Err(Press::failed(toast, why.line));
                }
            } else if pr.is_waiting_for_gate() {
                if let Err(why) = pr.enter(
                    ctx,
                    prw_pr::pr::Pr::InReview,
                    Who::You,
                    "Review now on a PR waiting for gate",
                ) {
                    return Err(Press::failed(toast, why.line));
                }
            } else if pr.is_your_call() || pr.is_stopped() {
                let why = if pr.is_your_call() {
                    "Review now on a PR in Your call"
                } else {
                    "Review now on a stopped PR"
                };
                if let Err(why) = pr.enter(ctx, prw_pr::pr::Pr::InReview, Who::You, why) {
                    return Err(Press::failed(toast, why.line));
                }
            }
        }
        let asked = (if on.picture.mine {
            PrivateReview::can_review(ctx, key)
        } else {
            Ok(())
        })
        .and_then(|()| Self::ask_for(ctx, key, &on.picture, ask));
        match asked {
            Ok(()) => Ok(on),
            Err(why) => Err(Press::failed(toast, why.line)),
        }
    }

    pub(super) fn ask_for(
        ctx: &mut Ctx,
        key: &str,
        picture: &Picture,
        ask: AskFor,
    ) -> Result<(), Failure> {
        if Self::look_waits(ctx, key)? {
            Act::drop_queued(ctx, key)?;
        }
        let mut entry = if let (Some("queued"), Some(entry)) = (
            ReviewPass::of(key).state(ctx)?.as_deref(),
            Entry::get(ctx.conn, key)?,
        ) {
            entry
        } else {
            ReviewPass::of(key).queue(ctx)?;
            Entry {
                at: ctx.now,
                lines: picture.size,
                head: picture.head_str().to_string(),
                mine: picture.mine,
                ..Entry::default()
            }
        };
        if ask == AskFor::Full {
            entry.reads = Reads::Whole;
        }
        entry.asked = Some(Entry::next_ask(ctx.conn)?);
        entry.placed = None;
        entry.put(ctx.conn, key)
    }

    fn look_waits(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(ReviewPass::of(key).state(ctx)?.as_deref() == Some("queued")
            && short::Kind::read(ctx.conn, key)?.is_some())
    }

    pub(super) fn front_in(&self, lane: &impl CtxLane, key: &str, toast: &str) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let close = self.press.start.close();
        let done = || View::write_in(lane, state_dir, &close).or_log("review view");
        let (state, held, queue) = match lane.read(|ctx| {
            let state = ReviewPass::of(key)
                .state(ctx)
                .ok()
                .flatten()
                .unwrap_or_default();
            let held: Vec<Hold> = Hold::kept(ctx.conn, key)
                .unwrap_or_default()
                .into_iter()
                .filter(|hold| hold.reason != Reason::Hours)
                .collect();
            let queue = Start::queue_of(ctx, key);
            (state, held, queue)
        }) {
            Ok(read) => read,
            Err(why) => return Press::failed(toast, why.line),
        };
        let holder_id = close
            .holder_in(lane, key)
            .ok()
            .flatten()
            .map(|session| session.id.clone());
        let free = close.free_in(lane, queue).unwrap_or(0);
        if let Some(said) = PressRule::front_early(
            toast,
            &state,
            Hold::latest(&held).map(|hold| hold.reason),
            holder_id.as_deref(),
            free,
        ) {
            done();
            return said;
        }
        let asked = match lane.read(|ctx| self.question(ctx, key)) {
            Ok(Ok(asked)) => asked,
            Ok(Err(why)) | Err(why) => {
                done();
                return Press::failed(toast, why.line);
            }
        };
        let how = Rules::when_busy(state_dir);
        let now = Rules::at_once(state_dir, queue) as u64;
        let answer = match PressRule::decide_busy_front(
            &how,
            asked[&how].is_null(),
            asked["add"].is_null(),
            now,
            reviewrules::ALWAYS_PAST,
        ) {
            BusyFrontChoice::StartBusyAction(chosen) => self.busy_answer_in(lane, key, &chosen),
            BusyFrontChoice::ReturnWaitingWithQuestion { add_kept } => {
                let mut busy = asked.clone();
                if add_kept {
                    busy["kept"] = json!("add");
                }
                done();
                return Said {
                    ok: true,
                    message: format!("{toast}: waits at the front, its queue's workers are busy"),
                    extra: json!({"busy": busy}),
                };
            }
        };
        done();
        match answer {
            Ok(line) => Said::new(true, format!("{toast}: {line}")),
            Err(why) => Press::failed(toast, why),
        }
    }

    pub(super) fn busy_in(&self, lane: &impl CtxLane, pr: &PrKey, how: &str, always: bool) -> Said {
        let state_dir = self.press.start.parts.state_dir;
        let on = match lane.read(|ctx| Press::not_known_closed(ctx, state_dir, pr)) {
            Ok(Ok(on)) => on,
            Ok(Err(said)) => return said,
            Err(why) => return Press::failed(&pr.shown(), why.line),
        };
        if !Rules::is_way(how) {
            return Press::failed(&on.toast, format!("{how} is not a way"));
        }
        if always {
            let saved = Settings::put(state_dir, &["auto_review", "when_busy"], json!(how));
            if let Err(why) = saved {
                return Press::failed(&on.toast, why);
            }
        }
        let line = self.busy_answer_in(lane, &on.key, how);
        View::write_in(lane, state_dir, &self.press.start.close()).or_log("review view");
        match line {
            Ok(line) => Said::new(true, format!("{}: {line}", on.toast)),
            Err(why) => Press::failed(&on.toast, why),
        }
    }

    fn busy_answer_in(&self, lane: &impl CtxLane, key: &str, how: &str) -> Result<String, Error> {
        let state_dir = self.press.start.parts.state_dir;
        let queue = lane.read(|ctx| Start::queue_of(ctx, key))?;
        match how {
            "pause" => {
                let victim = lane
                    .read(|ctx| Self::last_by_itself(ctx, queue))?
                    .ok_or("no review runs that can be paused")?;
                self.press
                    .pause_ctl()
                    .pause_it_in(lane, &victim, Some(key))?;
            }
            "add" => {
                let now = Rules::at_once(state_dir, queue) as u64;
                if now >= reviewrules::MOST {
                    return Err(Error::Refused(format!(
                        "{} workers is the most",
                        reviewrules::MOST
                    )));
                }
                PressQueue::set_at_once(state_dir, queue, now + 1)?;
            }
            "wait" => return Ok("waits at the front".into()),
            other => return Err(Error::Refused(format!("{other} is not a way"))),
        }
        self.press.start.next_in(lane)?;
        let running = lane.read(|ctx| {
            ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("running")
        })?;
        Ok(if running {
            "review started".into()
        } else {
            "waits at the front".into()
        })
    }

    fn last_by_itself(ctx: &Ctx, queue: &str) -> Option<String> {
        let mut running: Vec<(i64, bool, String)> = Start::running_in(ctx, queue)
            .ok()?
            .into_iter()
            .map(|key| {
                let since = prw_store::door::Kept::read(ctx.conn, pass::PASS, &key)
                    .ok()
                    .flatten()
                    .map_or(0, |kept| kept.since);
                (
                    since,
                    ReviewPass::of(&key).by_hand(ctx).unwrap_or(false),
                    key,
                )
            })
            .collect();
        running.sort();
        let itself = running.iter().rev().find(|(_, by_hand, _)| !by_hand);
        itself
            .or_else(|| running.first())
            .map(|(_, _, key)| key.clone())
    }

    fn question(&self, ctx: &Ctx, key: &str) -> Result<Value, Failure> {
        let state_dir = self.press.start.parts.state_dir;
        let queue = Start::queue_of(ctx, key);
        let n = Rules::at_once(state_dir, queue);
        let pr_key: PrKey = key.parse()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let worker = Rules::worker(queue).unwrap_or("review");
        let title = if n > 1 {
            format!("All {n} {worker} workers are busy")
        } else {
            format!("The {worker} worker is busy")
        };
        let add = (n as u64) < reviewrules::MOST;
        Ok(json!({
            "key": key, "queue": queue, "title": title, "sub": format!("Start {repo} #{number} now?"),
            "pause": Self::pause_answer(ctx, queue),
            "add": add.then(|| json!({
                "title": "Add another worker and start it",
                "text": format!("{} reviews at the same time: more of your usage at once.", n + 1),
            })),
            "wait": {"title": "Wait at the front", "text": "It starts when a worker is free."},
        }))
    }

    fn pause_answer(ctx: &Ctx, queue: &str) -> Value {
        let Some(victim) = Self::last_by_itself(ctx, queue) else {
            return Value::Null;
        };
        let Ok(pr_key) = victim.parse::<PrKey>() else {
            return Value::Null;
        };
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let short = format!("{repo} #{number}");
        let since = prw_store::door::Kept::read(ctx.conn, pass::PASS, &victim)
            .ok()
            .flatten()
            .map_or(0, |kept| kept.since);
        let at = clock::local_time(since);
        let who = if ReviewPass::of(&victim).by_hand(ctx).unwrap_or(false) {
            format!("{short}, the one you asked for first, started at {at}")
        } else {
            format!("{short} started by itself at {at}")
        };
        let keeps = if Start::queue_of(ctx, &victim) == MINE {
            "Nothing of it is on GitHub."
        } else {
            "Its lock stays on GitHub."
        };
        json!({
            "repo": repo, "pr": number, "title": format!("Pause {short} and start it"),
            "text": format!("{who}. It keeps its work and goes on next, in its own session. {keeps}"),
        })
    }
}
