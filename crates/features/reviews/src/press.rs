//! The presses of the review queue, as the page sends them and as `prw review-now | review-stop | queue-order` say them:
//! Review now (and Go first), Stop, Close, Pause, Resume, the busy question's answer, your own order and how many
//! passes run at once. Each answers `Said`: whether it did it, one line, and what the page also needs (the question).
use std::path::Path;

use prw_core::pass::PassEvent;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::{clock, settings};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::{end, record};
use serde_json::{json, Value};

use crate::queue::{self, Entry};
use crate::rules::{self, QUEUES};
use crate::{busy, holds, hung, limit, pass, start, view};

pub struct Said {
    pub ok: bool,
    pub message: String,
    /// More the page reads: `busy` or `ask`.
    pub extra: Value,
}

pub(crate) fn said(ok: bool, message: impl Into<String>) -> Said {
    Said {
        ok,
        message: message.into(),
        extra: json!({}),
    }
}

pub(crate) fn no(message: impl Into<String>) -> Said {
    said(false, message)
}

/// The press's PR: a watched repo's open PR of someone else.
struct Target {
    key: String,
    toast: String,
    picture: Picture,
}

/// The PR a press names: a watched repo and a number, open or not. Its key and its name for the toast.
fn named(state_dir: &Path, request: &Value) -> Result<(String, String), Said> {
    let name = request["repo"].as_str().unwrap_or_default();
    let number = request["pr"].as_u64().unwrap_or_default();
    if settings::repo(state_dir, name).is_none() || number == 0 {
        return Err(no("which PR?"));
    }
    Ok((
        PrKey::new(name, number).to_string(),
        format!("{name} #{number}"),
    ))
}

fn target(ctx: &Ctx, state_dir: &Path, request: &Value) -> Result<Target, Said> {
    let (key, toast) = named(state_dir, request)?;
    let open = PullRequest::is_open_at(ctx, &key);
    let Some(picture) = ctx.picture(&key).ok().filter(|_| open) else {
        return Err(no(format!("{toast} is not an open PR")));
    };
    if picture.draft {
        return Err(no(format!("{toast} is a draft: nothing to review yet")));
    }
    Ok(Target {
        key,
        toast,
        picture,
    })
}

fn failed(toast: &str, why: impl std::fmt::Display) -> Said {
    no(format!("{toast}: {why}"))
}

impl Said {
    /// Move to Quiet and Back to Your turn: a teammate's PR held by hand, or released.
    pub fn quiet(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
        let (key, toast) = match named(state_dir, request) {
            Ok(named) => named,
            Err(said) => return said,
        };
        let back = request["action"] == "quiet-back";
        let moved = PullRequest::load(ctx, &key).and_then(|pr| {
            if back {
                pr.back_from_quiet(ctx)
            } else {
                pr.move_to_quiet(ctx)
            }
        });
        match moved {
            Ok(_) if back => said(true, format!("{toast}: back from Quiet")),
            Ok(_) => said(true, format!("{toast}: moved to Quiet")),
            Err(why) => failed(&toast, why.line),
        }
    }
}

/// Review now and Go first: that PR queued for a full review, at the front, at any hour, within the size and daily
/// limits; started at once when a worker is free, else the question of the queue.
pub fn now(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let on = match target(ctx, state_dir, request) {
        Ok(on) => on,
        Err(said) => return said,
    };
    let (key, toast) = (&on.key, &on.toast);
    let rules = rules::read(state_dir);
    match pass::state(ctx, key) {
        Ok(Some(state)) if state == "running" => return failed(toast, "its review runs now"),
        Ok(Some(state)) if state == "paused" => {
            return failed(toast, "its review is paused: Resume it")
        }
        Err(why) => return failed(toast, why.line),
        _ => {}
    }
    if let Some(why) = rules.too_big(on.picture.size) {
        return failed(toast, why);
    }
    match (rules.max_per_day, limit::today(ctx.conn, ctx.now)) {
        (Some(max), Ok(today)) if today >= max => {
            let until = clock::stamp(crate::time::midnight(ctx.now));
            return failed(
                toast,
                format!("the limit of {max} a day is reached until {until}"),
            );
        }
        (_, Err(why)) => return failed(toast, why.line),
        _ => {}
    }
    let asked = (if on.picture.mine {
        crate::mine::can_review(ctx, key)
    } else {
        Ok(())
    })
    .and_then(|()| ask_for(ctx, key, on.picture.size))
    .and_then(|()| start::next(ctx, state_dir));
    match asked {
        Ok(()) => front(ctx, state_dir, key, toast),
        Err(why) => failed(toast, why.line),
    }
}

/// Queue `key` as asked for, in press order, out of your own order.
fn ask_for(ctx: &mut Ctx, key: &str, lines: u32) -> Result<(), prw_core::wire::Failure> {
    let mut entry = match (
        pass::state(ctx, key)?.as_deref(),
        queue::get(ctx.conn, key)?,
    ) {
        (Some("queued"), Some(entry)) => entry,
        _ => {
            pass::queue(ctx, key)?;
            Entry {
                at: ctx.now,
                lines,
                ..Entry::default()
            }
        }
    };
    entry.asked = Some(queue::next_ask(ctx.conn)?);
    entry.placed = None;
    queue::put(ctx.conn, key, &entry)
}

/// What a pass that was asked for is doing after the queue's turn: running, held, or waiting for a worker (the
/// question of the queue, or what the settings answer).
fn front(ctx: &mut Ctx, state_dir: &Path, key: &str, toast: &str) -> Said {
    let at = |ctx: &Ctx| pass::state(ctx, key).ok().flatten().unwrap_or_default();
    let done = |ctx: &mut Ctx| {
        let _ = view::write(ctx, state_dir);
    };
    if at(ctx) == "running" {
        done(ctx);
        return said(true, format!("{toast}: review started"));
    }
    let held = holds::kept(ctx.conn, key).unwrap_or_default();
    if let Some(hold) = holds::latest(&held) {
        done(ctx);
        return said(true, format!("{toast}: queued, held by {}", hold.reason));
    }
    // a PR its own session holds needs no other worker; with a worker free nothing asks (the old app: bin/busyfront.py)
    if let Ok(Some(session)) = start::holder(ctx, key) {
        done(ctx);
        return said(
            true,
            format!("{toast}: queued, waits for {session} to close"),
        );
    }
    let queue = start::queue_of(ctx, key);
    if start::free(ctx, state_dir, queue).unwrap_or(0) > 0 {
        done(ctx);
        return said(true, format!("{toast}: waits at the front"));
    }
    let asked = match busy::question(ctx, state_dir, key) {
        Ok(asked) => asked,
        Err(why) => {
            done(ctx);
            return failed(toast, why.line);
        }
    };
    let how = rules::when_busy(state_dir);
    let now = rules::at_once(state_dir, queue) as u64;
    let answer = if how == "wait"
        || (how != "ask" && !asked[&how].is_null() && !(how == "add" && now >= rules::ALWAYS_PAST))
    {
        busy_answer(ctx, state_dir, key, &how)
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
        Ok(line) => said(true, format!("{toast}: {line}")),
        Err(why) => failed(toast, why),
    }
}

/// Make room for `key` as `how` says: pause the review that started last by itself, add a worker, or wait.
fn busy_answer(ctx: &mut Ctx, state_dir: &Path, key: &str, how: &str) -> Result<String, String> {
    let queue = start::queue_of(ctx, key);
    match how {
        "pause" => {
            let victim = last_by_itself(ctx, queue).ok_or("no review runs that can be paused")?;
            pause_it(ctx, state_dir, &victim, Some(key)).map_err(|why| why.line)?;
        }
        "add" => {
            let now = rules::at_once(state_dir, queue) as u64;
            if now >= rules::MOST {
                return Err(format!("{} workers is the most", rules::MOST));
            }
            set_at_once(state_dir, queue, now + 1)?;
        }
        "wait" => return Ok("waits at the front".into()),
        other => return Err(format!("{other} is not a way")),
    }
    start::next(ctx, state_dir).map_err(|why| why.line)?;
    Ok(
        if pass::state(ctx, key).ok().flatten().as_deref() == Some("running") {
            "review started".into()
        } else {
            "waits at the front".into()
        },
    )
}

/// The running review to pause: the one that started by itself last; else the one you asked for first.
pub(crate) fn last_by_itself(ctx: &Ctx, queue: &str) -> Option<String> {
    let mut running: Vec<(i64, bool, String)> = start::running_in(ctx, queue)
        .ok()?
        .into_iter()
        .map(|key| {
            let since = prw_core::door::read(ctx.conn, pass::PASS, &key)
                .ok()
                .flatten()
                .map_or(0, |kept| kept.since);
            (since, pass::by_hand(ctx, &key).unwrap_or(false), key)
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
    state_dir: &Path,
    key: &str,
    next: Option<&str>,
) -> Result<(), prw_core::wire::Failure> {
    pass::advance(ctx, key, PassEvent::Pause, Who::You)?;
    pass::resume_next(ctx, key, next)?;
    holds::put(
        ctx.conn,
        key,
        vec![holds::Hold {
            reason: "pause".into(),
            since: ctx.now,
            until: None,
            limit: None,
        }],
    )?;
    start::tell(ctx, state_dir, key, "\u{1b}");
    Ok(())
}

/// Pause on a running pass.
pub fn pause(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let on = match target(ctx, state_dir, request) {
        Ok(on) => on,
        Err(said) => return said,
    };
    if pass::state(ctx, &on.key).ok().flatten().as_deref() != Some("running") {
        return failed(&on.toast, "no review runs to pause");
    }
    if let Err(why) = pause_it(ctx, state_dir, &on.key, None) {
        return failed(&on.toast, why.line);
    }
    let _ = start::next(ctx, state_dir).and_then(|()| view::write(ctx, state_dir));
    said(
        true,
        format!("{}: paused · goes on next, in its own session", on.toast),
    )
}

/// Resume on a paused pass: it goes on now when a worker is free, else first at the next one.
pub fn resume(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let on = match target(ctx, state_dir, request) {
        Ok(on) => on,
        Err(said) => return said,
    };
    if pass::state(ctx, &on.key).ok().flatten().as_deref() != Some("paused") {
        return failed(&on.toast, "no review is paused");
    }
    let queue = start::queue_of(ctx, &on.key);
    let free = start::free(ctx, state_dir, queue).unwrap_or(0) > 0;
    let done = if free {
        start::resume(ctx, state_dir, &on.key)
    } else {
        pass::resume_next(ctx, &on.key, Some(""))
    };
    let _ = view::write(ctx, state_dir);
    match done {
        Ok(()) if free => said(true, format!("{}: goes on", on.toast)),
        Ok(()) => said(
            true,
            format!("{}: goes on first at the next free worker", on.toast),
        ),
        Err(why) => failed(&on.toast, why.line),
    }
}

/// Stop: the pass ends now, its session closes, its worker is free; it is no try, so it does not start again by itself
/// for this head.
pub fn stop(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (key, toast) = match named(state_dir, request) {
        Ok(named) => named,
        Err(said) => return said,
    };
    let state = pass::state(ctx, &key).ok().flatten().unwrap_or_default();
    let ended = match state.as_str() {
        "queued" => pass::advance(ctx, &key, PassEvent::Drop, Who::App).map(|_| ()),
        "running" | "paused" => {
            hung::end_running(ctx, state_dir, &key, (PassEvent::Stop, Who::You))
        }
        _ => return failed(&toast, "no review to stop"),
    };
    let head = ctx.picture(&key).map(|picture| picture.head).ok();
    let cleaned = ended
        .and_then(|()| match head {
            Some(head) => pass::ended_on(ctx, &key, &head),
            None => Ok(()),
        })
        .and_then(|()| queue::del(ctx.conn, &key))
        .and_then(|()| holds::clear(ctx.conn, &key));
    if let Err(why) = cleaned {
        return failed(&toast, why.line);
    }
    let _ = start::next(ctx, state_dir).and_then(|()| view::write(ctx, state_dir));
    said(true, format!("{toast}: stopped"))
}

/// Close: a finished pass's window closes now, whatever its PR's state (merged, closed or draft too). A pass that
/// runs is ended with Stop.
pub fn close(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (key, toast) = match named(state_dir, request) {
        Ok(named) => named,
        Err(said) => return said,
    };
    if matches!(
        pass::state(ctx, &key).ok().flatten().as_deref(),
        Some("running" | "paused")
    ) {
        return failed(&toast, "its review has not ended: Stop ends it");
    }
    let session = record::of_pr(ctx.conn, &key)
        .ok()
        .flatten()
        .filter(|session| session.kind == Kind::Review);
    match session {
        Some(session) => match end::close(ctx.conn, state_dir, &session) {
            Ok(()) => said(true, format!("{toast}: its session is closed")),
            Err(why) => failed(&toast, why),
        },
        None => failed(&toast, "no session is open"),
    }
}

/// The busy question's answer: `how` is pause, add or wait; `always` keeps it for next time.
pub fn busy(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let on = match target(ctx, state_dir, request) {
        Ok(on) => on,
        Err(said) => return said,
    };
    let how = request["how"].as_str().unwrap_or_default();
    if request["always"].as_bool() == Some(true) {
        let saved = settings::put(state_dir, &["auto_review", "when_busy"], json!(how));
        if let Err(why) = saved {
            return failed(&on.toast, why);
        }
    }
    let line = busy_answer(ctx, state_dir, &on.key, how);
    let _ = view::write(ctx, state_dir);
    match line {
        Ok(line) => said(true, format!("{}: {line}", on.toast)),
        Err(why) => failed(&on.toast, why),
    }
}

/// Your own order of the queue, or `order` None for the automatic one.
pub fn order(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let queued = pass::keys_in(ctx, "queued").unwrap_or_default();
    let names: Vec<String> = request["order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|key| key.as_str().map(String::from))
        .collect();
    let reset = request["reset"].as_bool() == Some(true);
    let wanted: Vec<&String> = names.iter().filter(|key| queued.contains(key)).collect();
    if !reset && wanted.is_empty() {
        return no(if names.is_empty() {
            "which order?"
        } else {
            "Nothing of that is queued now."
        });
    }
    for key in &queued {
        let rank = wanted.iter().position(|name| *name == key);
        if let Ok(Some(mut entry)) = queue::get(ctx.conn, key) {
            entry.placed = rank.and_then(|rank| u32::try_from(rank).ok());
            let _ = queue::put(ctx.conn, key, &entry);
        }
    }
    let _ = view::write(ctx, state_dir);
    if reset {
        return said(true, "Queue back to the automatic order");
    }
    let named: Vec<String> = wanted.iter().map(|key| PrKey::shown_of(key)).collect();
    let moved = request["moved"]
        .as_str()
        .filter(|moved| wanted.iter().any(|key| *key == moved));
    let mut answer = said(
        true,
        format!("Queue reordered by you: {}", named.join(", ")),
    );
    if let Some(moved) = moved {
        if let Ok(pr) = moved.parse::<PrKey>() {
            let again = json!({"repo": pr.repo(), "pr": pr.number()});
            let front = now(ctx, state_dir, &again);
            answer.extra = front.extra;
        }
    }
    answer
}

/// The queued keys in the order they start in, one per line (for `prw queue-order`).
pub fn listed(ctx: &Ctx, state_dir: &Path) -> Vec<String> {
    let queued = pass::keys_in(ctx, "queued").unwrap_or_default();
    let entries = queue::all(ctx.conn)
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| queued.contains(key))
        .collect();
    queue::in_order(entries, ctx.now, rules::read(state_dir).max_wait)
}

fn set_at_once(state_dir: &Path, queue: &str, n: u64) -> Result<(), String> {
    settings::put(state_dir, &["auto_review", "at_once", queue], json!(n))
}

/// How many passes of a queue run at once, 1 to 8. A higher number asks first; it saves with `ack`.
pub fn at_once(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let queue = request["queue"].as_str().unwrap_or_default();
    let Some(worker) = rules::worker(queue) else {
        return no(format!(
            "which queue? {}",
            QUEUES.map(|(name, _)| name).join(" or ")
        ));
    };
    let Some(n) = request["n"]
        .as_u64()
        .filter(|n| (1..=rules::MOST).contains(n))
    else {
        return no(format!("workers are 1 to {}", rules::MOST));
    };
    let now = rules::at_once(state_dir, queue) as u64;
    if n > now && request["ack"].as_bool() != Some(true) {
        let title = format!("Add another {worker} worker?");
        let sub = format!("{n} reviews would run at the same time, each using your Claude usage.");
        // Rust keeps no memory of a review yet: the cost says "not known yet" (mb null) until it does
        let past = n > rules::ALWAYS_PAST;
        let costs = if past {
            json!([{"reviews": rules::reviews_in(queue), "mb": null, "of": null}])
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
    if let Err(why) = set_at_once(state_dir, queue, n) {
        return no(why);
    }
    let _ = start::next(ctx, state_dir).and_then(|()| view::write(ctx, state_dir));
    said(true, format!("{worker} workers: {n}"))
}
