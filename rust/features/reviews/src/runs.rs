//! The runs of a PR, kept in pr-watch.db: a pass keeps where it entered its steps while it runs, and at its end (or its
//! stop) one run is saved, never rewritten: its kind, head, times, outcome, steps and every row its session did.
//! `GET /api/runs` lists a PR's runs, newest first, and gives one; a running card shows its steps (`progress`) and a
//! finished one What it did (`reviewed`). Past `KEEP` runs the oldest without findings go first.
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use prw_core::{clock, keep};
use prw_pr::engine::Ctx;
use prw_sessions::did;
use serde_json::{json, Value};

use crate::lock::STEPS;
use crate::passsteps::{self, Ending, Pass};
use crate::{claim, pass};

/// The steps a pass entered, with the time (key: the PR).
const MOVES: &str = "review-moves";
/// How many comments the pass posted (key: the PR).
const COMMENTS: &str = "review-comments";
/// A run (key: `<PR>@<end>`) and the PR's runs listed, newest first (key: the PR).
const RUN: &str = "review-run";
const RUNS: &str = "review-runs";
/// Runs kept per PR: a disk guard.
const KEEP: usize = 200;
/// The step a private review begins at: it has no lock, so it begins reading the code.
pub const PRIVATE_FIRST: usize = 3;

/// How a pass ended.
pub enum How {
    /// It finished with this many findings.
    Finished {
        findings: usize,
    },
    Stopped,
}

pub struct Ended<'a> {
    pub session: &'a str,
    pub head: &'a str,
    pub private: bool,
    pub how: How,
}

pub(crate) fn moves(conn: &Connection, key: &str) -> Result<Vec<(usize, i64)>, Failure> {
    Ok(keep::note_get(conn, MOVES, key)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

fn put_moves(conn: &mut Connection, key: &str, moves: &[(usize, i64)]) -> Result<(), Failure> {
    keep::note_put(conn, MOVES, key, &json!(moves).to_string())
}

/// A pass begins at step `first`: what the session did before is forgotten.
pub fn begin(ctx: &mut Ctx, key: &str, session: &str, first: usize) -> Result<(), Failure> {
    let now = ctx.now;
    did::clear(ctx.conn, session).map_err(usage)?;
    put_moves(ctx.conn, key, &[(first, now)])?;
    keep::note_put(ctx.conn, COMMENTS, key, "0")
}

/// The session says it is at `step` (1 to 6).
pub fn moved(ctx: &mut Ctx, key: &str, step: usize) -> Result<(), Failure> {
    let (now, step) = (ctx.now, step.clamp(1, STEPS.len()));
    let mut kept = moves(ctx.conn, key)?;
    if kept.last().is_some_and(|(last, _)| *last != step) {
        kept.push((step, now));
        put_moves(ctx.conn, key, &kept)?;
    }
    Ok(())
}

/// The pass posted `more` comments.
pub fn commented(ctx: &mut Ctx, key: &str, more: usize) -> Result<(), Failure> {
    let total = posted(ctx.conn, key)? + more;
    keep::note_put(ctx.conn, COMMENTS, key, &total.to_string())
}

/// How many comments the pass posted.
pub fn posted(conn: &Connection, key: &str) -> Result<usize, Failure> {
    Ok(counted(conn, key)?.unwrap_or_default())
}

/// The same, none when no pass is counting (it ended, or none began here).
pub(crate) fn counted(conn: &Connection, key: &str) -> Result<Option<usize>, Failure> {
    Ok(keep::note_get(conn, COMMENTS, key)?.and_then(|text| text.parse().ok()))
}

fn plural(count: usize) -> String {
    format!("{count} finding{}", if count == 1 { "" } else { "s" })
}

/// The run a pass is, from what it kept: None when no pass began here.
fn built(ctx: &Ctx, key: &str, ended: &Ended) -> Result<Option<Value>, Failure> {
    let moves = moves(ctx.conn, key)?;
    let Some(&(_, began)) = moves.first() else {
        return Ok(None);
    };
    let rows = did::of(ctx.conn, ended.session).map_err(usage)?;
    let skips: &[(usize, &str)] = if ended.private {
        &passsteps::PRIVATE
    } else {
        &[]
    };
    let pass = Pass {
        moves: &moves,
        skips,
    };
    let (ending, findings) = match ended.how {
        How::Stopped => (Ending::Stopped, 0),
        How::Finished { findings } => {
            let last = if ended.private {
                PRIVATE_FIRST + 1
            } else {
                STEPS.len()
            };
            (
                Ending::Finished {
                    last,
                    comments: findings,
                },
                findings,
            )
        }
    };
    let (outcome, tone) = match (&ending, findings) {
        (Ending::Stopped, _) => ("stopped".to_string(), "red"),
        (_, 0) => ("nothing new".to_string(), "green"),
        (_, count) => (plural(count), "amber"),
    };
    let steps = passsteps::steps(&pass, &rows, &ending);
    Ok(Some(json!({
        "kind": if ended.private { "private" } else { "full" }, "head": ended.head.chars().take(7).collect::<String>(),
        "startedAt": clock::stamp(began), "endedAt": clock::stamp(ctx.now),
        "outcome": outcome, "tone": tone, "findings": findings,
        "title": passsteps::title(&steps, &ending), "steps": steps, "did": passsteps::did(&pass, &rows),
    })))
}

fn summary(run: &Value) -> Value {
    json!({
        "at": run["endedAt"], "head": run["head"], "outcome": run["outcome"], "tone": run["tone"],
        "findings": run["findings"], "kind": run["kind"],
    })
}

/// Save the run a pass was and forget what it kept: a second end of the same pass saves nothing.
pub fn end(ctx: &mut Ctx, key: &str, ended: &Ended) -> Result<(), Failure> {
    let Some(run) = built(ctx, key, ended)? else {
        return Ok(());
    };
    let at = run["endedAt"].as_str().unwrap_or_default().to_string();
    keep::note_put(ctx.conn, RUN, &format!("{key}@{at}"), &run.to_string())?;
    let mut listed = list(ctx.conn, key)?;
    listed.retain(|one| one["at"] != run["endedAt"]);
    listed.insert(0, summary(&run));
    while listed.len() > KEEP {
        let oldest = listed.iter().rposition(|one| one["findings"] == 0);
        let gone = listed.remove(oldest.unwrap_or(listed.len() - 1));
        let name = format!("{key}@{}", gone["at"].as_str().unwrap_or_default());
        keep::note_del(ctx.conn, RUN, &name)?;
    }
    keep::note_put(ctx.conn, RUNS, key, &json!(listed).to_string())?;
    did::clear(ctx.conn, ended.session).map_err(usage)?;
    keep::note_del(ctx.conn, MOVES, key)?;
    keep::note_del(ctx.conn, COMMENTS, key)
}

/// The pass of `key` was stopped, or its session let it go: its run so far is saved. It is never in the way of what
/// ends the pass, so a run that cannot be kept is not told.
pub fn stopped(ctx: &mut Ctx, key: &str, private: bool) {
    let session = pass::session(ctx, key).ok().flatten().unwrap_or_default();
    let head = pass::head_read(ctx, key).ok().flatten().unwrap_or_default();
    let ended = Ended {
        session: &session,
        head: &head,
        private,
        how: How::Stopped,
    };
    let _ = end(ctx, key, &ended);
}

/// A PR's runs, newest first: [{at, head, outcome, tone, findings, kind}].
pub fn list(conn: &Connection, key: &str) -> Result<Vec<Value>, Failure> {
    Ok(keep::note_get(conn, RUNS, key)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// The whole run of `key` that ended at `at`.
pub fn one(conn: &Connection, key: &str, at: &str) -> Result<Option<Value>, Failure> {
    Ok(keep::note_get(conn, RUN, &format!("{key}@{at}"))?
        .and_then(|text| serde_json::from_str(&text).ok()))
}

/// What a card says of a pass that runs: its step, the six steps with their counts and every row so far.
fn progress(conn: &Connection, key: &str) -> Result<Option<Value>, Failure> {
    let moves = moves(conn, key)?;
    let Some(&(step, began)) = moves.last() else {
        return Ok(None);
    };
    let session = pass::session_in(conn, key)?.unwrap_or_default();
    let rows = did::of(conn, &session).map_err(usage)?;
    let pass = Pass {
        moves: &moves,
        skips: &[],
    };
    let steps = passsteps::steps(&pass, &rows, &Ending::Running);
    let lock = claim::lock(conn, key)?.unwrap_or_default();
    let changed = rows.last().map_or(0, |row| row.at).max(lock.at).max(began);
    Ok(Some(json!({
        "step": step, "of": STEPS.len(), "name": STEPS[step - 1], "detail": lock.detail, "waiting": null,
        "actions": steps[step - 1]["actions"], "steps": steps, "did": passsteps::did(&pass, &rows),
        "changedAt": clock::stamp(changed),
    })))
}

/// A "reviewing" lock with no update for this long is slow, then stuck (the old server's `with_progress`).
const LOCK_SLOW: i64 = 300;
const LOCK_STUCK: i64 = 600;

/// The card's `lock` of a pass this Mac runs: its progress under the lock's names, with how long it has been quiet.
/// The lock's link and time on GitHub are not kept here, so `url` stays out.
fn lock_of(progress: &Value, now: i64) -> Value {
    let changed = progress["changedAt"].as_str().unwrap_or_default();
    let age = clock::parse(changed).map_or(0, |at| (now - at).max(0));
    let state = match age {
        age if age >= LOCK_STUCK => "stuck",
        age if age >= LOCK_SLOW => "slow",
        _ => "ok",
    };
    let mut lock = json!({"changedAt": changed, "age": age, "state": state, "local": true});
    for key in [
        "step", "of", "name", "detail", "waiting", "actions", "steps", "did",
    ] {
        lock[key] = progress[key].clone();
    }
    lock
}

/// The last pass of `key` as a finished card shows it; none when it was stopped (the card says it stopped early).
fn reviewed(conn: &Connection, key: &str) -> Result<Option<Value>, Failure> {
    let last = list(conn, key)?
        .into_iter()
        .next()
        .filter(|last| last["tone"] != "red");
    let run = match last {
        Some(last) => one(conn, key, last["at"].as_str().unwrap_or_default())?,
        None => None,
    };
    Ok(run.map(|run| {
        json!({
            "steps": run["steps"], "title": run["title"], "did": run["did"],
            "startedAt": run["startedAt"], "endedAt": run["endedAt"], "head": run["head"],
        })
    }))
}

/// Puts `background.progress` on the card of a pass that runs and `past.reviewed` on one whose session closed.
pub fn on_cards(conn: &Connection, state: &mut Value) -> Result<(), Failure> {
    let put = |card: &mut Value| -> Result<(), Failure> {
        let key = format!(
            "{}#{}",
            card["repo"].as_str().unwrap_or_default(),
            card["number"]
        );
        if card["background"]["phase"] == "reviewing" {
            if let Some(progress) = progress(conn, &key)? {
                card["lock"] = lock_of(&progress, clock::now());
                card["background"]["progress"] = progress;
            }
        }
        if card["past"].is_object() {
            if let Some(reviewed) = reviewed(conn, &key)? {
                card["past"]["reviewed"] = reviewed;
            }
        }
        Ok(())
    };
    for list in state["repos"].as_array_mut().into_iter().flatten() {
        for card in list["prs"].as_array_mut().into_iter().flatten() {
            put(card)?;
        }
    }
    for card in state["myPrs"].as_array_mut().into_iter().flatten() {
        put(card)?;
    }
    Ok(())
}
