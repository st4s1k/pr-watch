//! The busy question of a full queue, in the fields the page reads (dashboard/ui/busyask/busyask.js): `title`, `sub`
//! and the three answers `pause`, `add` and `wait`, each `{title, text}`, null when not offered. `pause` also names the
//! review it pauses.
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;

use prw_core::clock;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use serde_json::{json, Value};

use crate::pass::ReviewPass;
use crate::{pass, press, rules, start};

/// The question for `key`, which waits at the front of a queue with no free worker.
pub fn question(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Value, Failure> {
    let queue = start::queue_of(ctx, key);
    let n = rules::at_once(state_dir, queue);
    let pr_key: PrKey = key.parse()?;
    let (repo, number) = (pr_key.repo(), pr_key.number());
    let worker = rules::worker(queue).unwrap_or("review");
    let title = if n > 1 {
        format!("All {n} {worker} workers are busy")
    } else {
        format!("The {worker} worker is busy")
    };
    let add = (n as u64) < rules::MOST;
    Ok(json!({
        "key": key, "queue": queue, "title": title, "sub": format!("Start {repo} #{number} now?"),
        "pause": pause_answer(ctx, queue),
        "add": add.then(|| json!({
            "title": "Add another worker and start it",
            "text": format!("{} reviews at the same time: more of your usage at once.", n + 1),
        })),
        "wait": {"title": "Wait at the front", "text": "It starts when a worker is free."},
    }))
}

/// The first answer: the review it pauses, in words; null when none may be.
fn pause_answer(ctx: &Ctx, queue: &str) -> Value {
    let Some(victim) = press::last_by_itself(ctx, queue) else {
        return Value::Null;
    };
    let Ok(pr_key) = victim.parse::<PrKey>() else {
        return Value::Null;
    };
    let (repo, number) = (pr_key.repo(), pr_key.number());
    let short = format!("{repo} #{number}");
    let since = prw_core::door::read(ctx.conn, pass::PASS, &victim)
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
    let keeps = if start::queue_of(ctx, &victim) == start::MINE {
        "Nothing of it is on GitHub."
    } else {
        "Its lock stays on GitHub."
    };
    json!({
        "repo": repo, "pr": number, "title": format!("Pause {short} and start it"),
        "text": format!("{who}. It keeps its work and goes on next, in its own session. {keeps}"),
    })
}
