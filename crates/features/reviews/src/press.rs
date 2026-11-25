//! The presses of the review queue, as the page sends them and as `prw review-now | review-stop | queue-order` say them:
//! Review now (and Go first), Stop, Close, Pause, Resume, the busy question's answer, your own order and how many
//! passes run at once. Each takes its PR and its own fields typed (prw-core's `Button` and `ReviewQueue`). Each answers
//! `Said`: whether it did it, one line, and what the page also needs (the question).

use prw_core::clock;
use prw_core::config::Settings;
use prw_core::pass::PassEvent;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::{end::End, record::Record};
use serde_json::{json, Value};

use crate::holds::Hold;
use crate::hung::Hung;
use crate::mine::PrivateReview;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::rules::Rules;
use crate::rules::{self, QUEUES};
use crate::start::Start;
use crate::start::MINE;
use crate::time::Day;
use crate::view::View;
use crate::{pass, Error};

pub struct Said {
    pub ok: bool,
    pub message: String,
    /// More the page reads: `busy` or `ask`. A refusal also gives its `line`: `message` without the PR's name, which a card
    /// of that PR says.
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

/// The press's PR: a watched repo's open PR of someone else.
struct Target {
    key: String,
    toast: String,
    picture: Picture,
}

/// The presses of the review queue.
pub struct Press;

impl Press {
    /// Move to Quiet, or `back` to Your turn: a teammate's PR held by hand, or released.
    pub fn quiet(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, back: bool) -> Said {
        let (key, toast) = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let moved = PullRequest::load(ctx, &key).and_then(|pr| {
            if back {
                pr.back_from_quiet(ctx)
            } else {
                pr.move_to_quiet(ctx)
            }
        });
        match moved {
            Ok(_) if back => Said::new(true, format!("{toast}: back from Quiet")),
            Ok(_) => Said::new(true, format!("{toast}: moved to Quiet")),
            Err(why) => Self::failed(&toast, why.line),
        }
    }

    /// The PR a press names: a watched repo and a number, open or not. Its key and its name for the toast.
    pub(crate) fn named(state_dir: &StateDir, pr: &PrKey) -> Result<(String, String), Said> {
        if Settings::of(state_dir).repo(pr.repo()).is_none() || pr.number() == 0 {
            return Err(Said::no("which PR?"));
        }
        Ok((pr.to_string(), pr.shown()))
    }

    fn target(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<Target, Said> {
        let (key, toast) = Self::named(state_dir, pr)?;
        let open = PullRequest::is_open_at(ctx, &key);
        let Some(picture) = ctx.picture(&key).ok().filter(|_| open) else {
            return Err(Said::no(format!("{toast} is not an open PR")));
        };
        // your own draft is reviewed in private ("Act::reviewable"), so its review can be paused and resumed
        if picture.draft && !picture.mine {
            return Err(Said::no(format!(
                "{toast} is a draft: nothing to review yet"
            )));
        }
        Ok(Target {
            key,
            toast,
            picture,
        })
    }

    fn failed(toast: &str, why: impl std::fmt::Display) -> Said {
        let why = why.to_string();
        let mut said = Said::no(format!("{toast}: {why}"));
        said.extra = json!({"line": why});
        said
    }

    /// Review now and Go first: that PR queued for a full review, at the front, at any hour, within the size and daily
    /// limits; started at once when a worker is free, else the question of the queue.
    pub fn now(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        let (key, toast) = (&on.key, &on.toast);
        let rules = Rules::read(state_dir);
        match ReviewPass::of(key).state(ctx) {
            Ok(Some(state)) if state == "running" => {
                return Self::failed(toast, "its review runs now")
            }
            Ok(Some(state)) if state == "ending" => {
                return Self::failed(toast, "its review is posting its end: Stop ends it")
            }
            Ok(Some(state)) if state == "paused" => {
                return Self::failed(toast, "its review is paused: Resume it")
            }
            Err(why) => return Self::failed(toast, why.line),
            _ => {}
        }
        if let Some(why) = rules.too_big(on.picture.size) {
            return Self::failed(toast, why);
        }
        match (rules.max_per_day, Day::started(ctx.conn, ctx.now)) {
            (Some(max), Ok(today)) if today >= max => {
                let until = clock::stamp(Day::midnight(ctx.now));
                return Self::failed(
                    toast,
                    format!("the limit of {max} a day is reached until {until}"),
                );
            }
            (_, Err(why)) => return Self::failed(toast, why.line),
            _ => {}
        }
        let asked = (if on.picture.mine {
            PrivateReview::can_review(ctx, key)
        } else {
            Ok(())
        })
        .and_then(|()| Self::ask_for(ctx, key, on.picture.size))
        .and_then(|()| Start::next(ctx, state_dir));
        match asked {
            Ok(()) => Self::front(ctx, state_dir, key, toast),
            Err(why) => Self::failed(toast, why.line),
        }
    }

    /// Queue `key` as asked for, in press order, out of your own order.
    fn ask_for(ctx: &mut Ctx, key: &str, lines: u32) -> Result<(), prw_core::wire::Failure> {
        let mut entry = match (
            ReviewPass::of(key).state(ctx)?.as_deref(),
            Entry::get(ctx.conn, key)?,
        ) {
            (Some("queued"), Some(entry)) => entry,
            _ => {
                ReviewPass::of(key).queue(ctx)?;
                Entry {
                    at: ctx.now,
                    lines,
                    ..Entry::default()
                }
            }
        };
        entry.asked = Some(Entry::next_ask(ctx.conn)?);
        entry.placed = None;
        entry.put(ctx.conn, key)
    }

    /// What a pass that was asked for is doing after the queue's turn: running, held, or waiting for a worker (the
    /// question of the queue, or what the settings answer).
    fn front(ctx: &mut Ctx, state_dir: &StateDir, key: &str, toast: &str) -> Said {
        let at = |ctx: &Ctx| {
            ReviewPass::of(key)
                .state(ctx)
                .ok()
                .flatten()
                .unwrap_or_default()
        };
        let done = |ctx: &mut Ctx| {
            let _ = View::write(ctx, state_dir);
        };
        if at(ctx) == "running" {
            done(ctx);
            return Said::new(true, format!("{toast}: review started"));
        }
        let held = Hold::kept(ctx.conn, key).unwrap_or_default();
        if let Some(hold) = Hold::latest(&held) {
            done(ctx);
            return Said::new(true, format!("{toast}: queued, held by {}", hold.reason));
        }
        // a PR its own session holds needs no other worker; with a worker free nothing asks (the old app: bin/busyfront.py)
        if let Ok(Some(session)) = Start::holder(ctx, key) {
            done(ctx);
            return Said::new(
                true,
                format!("{toast}: queued, waits for {session} to close"),
            );
        }
        let queue = Start::queue_of(ctx, key);
        if Start::free(ctx, state_dir, queue).unwrap_or(0) > 0 {
            done(ctx);
            return Said::new(true, format!("{toast}: waits at the front"));
        }
        let asked = match Press::question(ctx, state_dir, key) {
            Ok(asked) => asked,
            Err(why) => {
                done(ctx);
                return Self::failed(toast, why.line);
            }
        };
        let how = Rules::when_busy(state_dir);
        let now = Rules::at_once(state_dir, queue) as u64;
        let answer = if how == "wait"
            || (how != "ask"
                && !asked[&how].is_null()
                && !(how == "add" && now >= rules::ALWAYS_PAST))
        {
            Self::busy_answer(ctx, state_dir, key, &how)
        } else {
            // the page asks; past ALWAYS_PAST a kept "add" still asks the workers' question, with its cost
            let mut busy = asked.clone();
            if how == "add" && !asked["add"].is_null() {
                busy["kept"] = json!("add");
            }
            done(ctx);
            return Said {
                ok: true,
                message: format!("{toast}: waits at the front, its queue's workers are busy"),
                extra: json!({"busy": busy}),
            };
        };
        done(ctx);
        match answer {
            Ok(line) => Said::new(true, format!("{toast}: {line}")),
            Err(why) => Self::failed(toast, why),
        }
    }

    /// Make room for `key` as `how` says: pause the review that started last by itself, add a worker, or wait.
    fn busy_answer(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        how: &str,
    ) -> Result<String, Error> {
        let queue = Start::queue_of(ctx, key);
        match how {
            "pause" => {
                let victim =
                    Self::last_by_itself(ctx, queue).ok_or("no review runs that can be paused")?;
                Self::pause_it(ctx, state_dir, &victim, Some(key))?;
            }
            "add" => {
                let now = Rules::at_once(state_dir, queue) as u64;
                if now >= rules::MOST {
                    return Err(Error::Refused(format!(
                        "{} workers is the most",
                        rules::MOST
                    )));
                }
                Self::set_at_once(state_dir, queue, now + 1)?;
            }
            "wait" => return Ok("waits at the front".into()),
            other => return Err(Error::Refused(format!("{other} is not a way"))),
        }
        Start::next(ctx, state_dir)?;
        Ok(
            if ReviewPass::of(key).state(ctx).ok().flatten().as_deref() == Some("running") {
                "review started".into()
            } else {
                "waits at the front".into()
            },
        )
    }

    /// The running review to pause: the one that started by itself last; else the one you asked for first.
    pub(crate) fn last_by_itself(ctx: &Ctx, queue: &str) -> Option<String> {
        let mut running: Vec<(i64, bool, String)> = Start::running_in(ctx, queue)
            .ok()?
            .into_iter()
            .map(|key| {
                let since = prw_core::door::Kept::read(ctx.conn, pass::PASS, &key)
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

    /// Esc in the pass's session, its worker freed. `next`: it goes on first at the next free worker once that PR started.
    fn pause_it(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        next: Option<&str>,
    ) -> Result<(), prw_core::wire::Failure> {
        let pass = ReviewPass::of(key);
        pass.advance(ctx, PassEvent::Pause, Who::You)?;
        pass.resume_next(ctx, next)?;
        Hold::put(
            ctx.conn,
            key,
            vec![Hold {
                reason: "pause".into(),
                since: ctx.now,
                until: None,
                limit: None,
            }],
        )?;
        Start::tell(ctx, state_dir, key, "\u{1b}");
        Ok(())
    }

    /// Pause on a running pass.
    pub fn pause(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        if ReviewPass::of(&on.key).state(ctx).ok().flatten().as_deref() != Some("running") {
            return Self::failed(&on.toast, "no review runs to pause");
        }
        if let Err(why) = Self::pause_it(ctx, state_dir, &on.key, None) {
            return Self::failed(&on.toast, why.line);
        }
        let _ = Start::next(ctx, state_dir).and_then(|()| View::write(ctx, state_dir));
        Said::new(
            true,
            format!("{}: paused · goes on next, in its own session", on.toast),
        )
    }

    /// Resume on a paused pass: it goes on now when a worker is free, else first at the next one.
    pub fn resume(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        if ReviewPass::of(&on.key).state(ctx).ok().flatten().as_deref() != Some("paused") {
            return Self::failed(&on.toast, "no review is paused");
        }
        let queue = Start::queue_of(ctx, &on.key);
        let free = Start::free(ctx, state_dir, queue).unwrap_or(0) > 0;
        let done = if free {
            Start::resume(ctx, state_dir, &on.key)
        } else {
            ReviewPass::of(&on.key).resume_next(ctx, Some(""))
        };
        let _ = View::write(ctx, state_dir);
        match done {
            Ok(()) if free => Said::new(true, format!("{}: goes on", on.toast)),
            Ok(()) => Said::new(
                true,
                format!("{}: goes on first at the next free worker", on.toast),
            ),
            Err(why) => Self::failed(&on.toast, why.line),
        }
    }

    /// Stop: the pass ends now, its session closes, its worker is free; it is no try, so it does not start again by itself
    /// for this head.
    pub fn stop(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let (key, toast) = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let state = ReviewPass::of(&key)
            .state(ctx)
            .ok()
            .flatten()
            .unwrap_or_default();
        let ended = match state.as_str() {
            "queued" => ReviewPass::of(&key)
                .advance(ctx, PassEvent::Drop, Who::App)
                .map(|_| ()),
            "running" | "paused" | "ending" => {
                Hung::end_running(ctx, state_dir, &key, PassEvent::Stop, Who::You)
            }
            _ => return Self::failed(&toast, "no review to stop"),
        };
        let head = ctx.picture(&key).map(|picture| picture.head).ok();
        let cleaned = ended
            .and_then(|()| match head {
                Some(head) => ReviewPass::of(&key).ended_on(ctx, &head),
                None => Ok(()),
            })
            .and_then(|()| Entry::del(ctx.conn, &key))
            .and_then(|()| Hold::clear(ctx.conn, &key));
        if let Err(why) = cleaned {
            return Self::failed(&toast, why.line);
        }
        let _ = Start::next(ctx, state_dir).and_then(|()| View::write(ctx, state_dir));
        Said::new(true, format!("{toast}: stopped"))
    }

    /// Close: a finished pass's window closes now, whatever its PR's state (merged, closed or draft too). A pass that
    /// runs is ended with Stop.
    pub fn close(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> Said {
        let (key, toast) = match Self::named(state_dir, pr) {
            Ok(named) => named,
            Err(said) => return said,
        };
        if matches!(
            ReviewPass::of(&key).state(ctx).ok().flatten().as_deref(),
            Some("running" | "paused" | "ending")
        ) {
            return Self::failed(&toast, "its review has not ended: Stop ends it");
        }
        let session = Record::of_pr(ctx.conn, &key)
            .ok()
            .flatten()
            .filter(|session| session.kind == Kind::Review);
        match session {
            Some(session) => match End::of(state_dir).close(ctx.conn, &session) {
                Ok(()) => Said::new(true, format!("{toast}: its session is closed")),
                Err(why) => Self::failed(&toast, why),
            },
            None => Self::failed(&toast, "no session is open"),
        }
    }

    pub fn busy(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey, how: &str, always: bool) -> Said {
        let on = match Self::target(ctx, state_dir, pr) {
            Ok(on) => on,
            Err(said) => return said,
        };
        if !Rules::is_way(how) {
            return Self::failed(&on.toast, format!("{how} is not a way"));
        }
        if always {
            let saved = Settings::put(state_dir, &["auto_review", "when_busy"], json!(how));
            if let Err(why) = saved {
                return Self::failed(&on.toast, why);
            }
        }
        let line = Self::busy_answer(ctx, state_dir, &on.key, how);
        let _ = View::write(ctx, state_dir);
        match line {
            Ok(line) => Said::new(true, format!("{}: {line}", on.toast)),
            Err(why) => Self::failed(&on.toast, why),
        }
    }

    /// Your own order of the queue, `keys` first to last, or `reset` for the automatic one. `moved` is the key you put
    /// at the front: it is asked for as Review now asks.
    pub fn order(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        keys: &[&str],
        reset: bool,
        moved: Option<&str>,
    ) -> Said {
        let queued = ReviewPass::keys_in(ctx, "queued").unwrap_or_default();
        let wanted: Vec<&str> = keys
            .iter()
            .copied()
            .filter(|key| queued.iter().any(|queued| queued == key))
            .collect();
        if !reset && wanted.is_empty() {
            return Said::no(if keys.is_empty() {
                "which order?"
            } else {
                "Nothing of that is queued now."
            });
        }
        for key in &queued {
            let rank = wanted.iter().position(|name| *name == key.as_str());
            if let Ok(Some(mut entry)) = Entry::get(ctx.conn, key) {
                entry.placed = rank.and_then(|rank| u32::try_from(rank).ok());
                let _ = entry.put(ctx.conn, key);
            }
        }
        let _ = View::write(ctx, state_dir);
        if reset {
            return Said::new(true, "Queue back to the automatic order");
        }
        let named: Vec<String> = wanted.iter().map(|key| PrKey::shown_of(key)).collect();
        let mut answer = Said::new(
            true,
            format!("Queue reordered by you: {}", named.join(", ")),
        );
        let moved = moved
            .filter(|moved| wanted.contains(moved))
            .and_then(|moved| moved.parse::<PrKey>().ok());
        if let Some(pr) = moved {
            answer.extra = Self::now(ctx, state_dir, &pr).extra;
        }
        answer
    }

    /// The queued keys in the order they start in, one per line (for `prw queue-order`).
    pub fn listed(ctx: &Ctx, state_dir: &StateDir) -> Vec<String> {
        let queued = ReviewPass::keys_in(ctx, "queued").unwrap_or_default();
        let entries = Entry::all(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|(key, _)| queued.contains(key))
            .collect();
        Entry::in_order(entries, ctx.now, Rules::read(state_dir).max_wait)
    }

    fn set_at_once(state_dir: &StateDir, queue: &str, n: u64) -> Result<(), Error> {
        Ok(Settings::put(
            state_dir,
            &["auto_review", "at_once", queue],
            json!(n),
        )?)
    }

    /// How many passes of a queue run at once, 1 to 8. A higher number asks first; it saves with `ack`.
    pub fn at_once(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        queue: &str,
        n: Option<u64>,
        ack: bool,
    ) -> Said {
        let Some(worker) = Rules::worker(queue) else {
            return Said::no(format!(
                "which queue? {}",
                QUEUES.map(|(name, _)| name).join(" or ")
            ));
        };
        let Some(n) = n.filter(|n| (1..=rules::MOST).contains(n)) else {
            return Said::no(format!("workers are 1 to {}", rules::MOST));
        };
        let now = Rules::at_once(state_dir, queue) as u64;
        if n > now && !ack {
            let title = format!("Add another {worker} worker?");
            let sub =
                format!("{n} reviews would run at the same time, each using your Claude usage.");
            // Rust keeps no memory of a review yet: the cost says "not known yet" (mb null) until it does
            let past = n > rules::ALWAYS_PAST;
            let costs = if past {
                json!([{"reviews": Rules::reviews_in(queue), "mb": null, "of": null}])
            } else {
                json!([])
            };
            return Said {
                ok: false,
                message: title.clone(),
                extra: json!({"ask": {
                    "title": title, "sub": sub, "text": sub,
                    "queue": queue, "n": n, "yes": "Add a worker",
                    "costs": costs, "least": rules::COST_LEAST, "always": past, "past": rules::ALWAYS_PAST,
                }}),
            };
        }
        if let Err(why) = Self::set_at_once(state_dir, queue, n) {
            return Said::no(why);
        }
        let _ = Start::next(ctx, state_dir).and_then(|()| View::write(ctx, state_dir));
        Said::new(true, format!("{worker} workers: {n}"))
    }

    /// The busy question of a full queue, in the fields the page reads (`dashboard/ui/busyask/busyask.js`): `title`,
    /// `sub` and the three answers `pause`, `add` and `wait`, each `{title, text}`, null when not offered. `pause` also
    /// names the review it pauses.
    ///
    /// The question for `key`, which waits at the front of a queue with no free worker.
    pub(crate) fn question(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Value, Failure> {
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
        let add = (n as u64) < rules::MOST;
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

    /// The first answer: the review it pauses, in words; null when none may be.
    fn pause_answer(ctx: &Ctx, queue: &str) -> Value {
        let Some(victim) = Self::last_by_itself(ctx, queue) else {
            return Value::Null;
        };
        let Ok(pr_key) = victim.parse::<PrKey>() else {
            return Value::Null;
        };
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let short = format!("{repo} #{number}");
        let since = prw_core::door::Kept::read(ctx.conn, pass::PASS, &victim)
            .ok()
            .flatten()
            .map_or(0, |kept| kept.since);
        let at = clock::local_minutes(since);
        let at = format!("{:02}:{:02}", at / 60, at % 60);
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
