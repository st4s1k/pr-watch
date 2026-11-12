//! Your session that holds a PR (`prw_sessions::owner::holder`) is told what waits on it, each item once by its own id,
//! with the words to answer. An item told and not answered (`prw ack` or `prw settled`) in 10 minutes lets the
//! fix session take the PR, never while your session waits at a prompt: it cannot answer before you do. Under a claim
//! on the ticket the session is told the same, and the fix session never takes the PR: the message says nothing of it.

use prw_core::claimed;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_pr::autofix;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::listed::Listed;
use prw_sessions::messenger;

use crate::message::{self, Open};

/// Seconds an item told has to be answered before the fix session takes the PR.
const WAIT: i64 = 10 * 60;
/// When an item was told to the holder (key: `<pr>/<id>`).
pub const TOLD: &str = "holdtold";
/// When the PR was first seen held by a session of yours (key: the PR).
pub const SINCE: &str = autofix::HELD_SINCE;
/// The words to answer with, after "Answer" or "Answer within 10 minutes".
const COMMANDS: &str = ", one command each: `prw ack`, or `prw settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).";

/// How to answer what was told: with the takeover and its 10 minutes only when the fix session `takes` the PR.
fn answer(takes: bool) -> String {
    if takes {
        format!(" Answer within 10 minutes{COMMANDS} No answer, and PR Watch's own session takes the PR.")
    } else {
        format!(" Answer{COMMANDS}")
    }
}

fn at(conn: &Connection, kind: &str, key: &str) -> Option<i64> {
    keep::note_get(conn, kind, key).ok()??.parse().ok()
}

/// The ids of the open items and comments.
pub fn open_ids(open: &Open) -> Vec<String> {
    let items = open.items.iter().map(|(id, _)| id.clone());
    items
        .chain(open.threads.iter().map(|thread| thread.id.clone()))
        .collect()
}

/// When the item was told to the holder.
pub fn told(conn: &Connection, key: &str, id: &str) -> Option<i64> {
    at(conn, TOLD, &format!("{key}/{id}"))
}

/// When the PR was first seen held by a session of yours.
pub fn since(conn: &Connection, key: &str) -> Option<i64> {
    at(conn, SINCE, key)
}

/// Whether the holder answered the item: `prw ack` reads it.
pub fn answered(conn: &Connection, key: &str, id: &str) -> bool {
    keep::note_get(conn, "read", &format!("{key}/{id}")).is_ok_and(|read| read.is_some())
}

/// A PR (`key`) of `ticket` that a session of yours holds.
pub struct Held<'a> {
    pub conn: &'a Connection,
    pub key: &'a str,
    pub ticket: &'a str,
}

impl Held<'_> {
    /// Whether the fix session may take the PR from your session: never while a claim holds the ticket.
    fn takes(&self) -> bool {
        claimed::held(self.conn, self.ticket).is_none()
    }

    /// Whether an item told to the holder waited its 10 minutes with no answer at `now`; never under a claim on the
    /// ticket, where no fix session waits to take the PR.
    pub fn silent(&self, open: &[String], now: i64) -> bool {
        let Self { conn, key, .. } = *self;
        self.takes()
            && open.iter().any(|id| {
                told(conn, key, id).is_some_and(|at| now - at >= WAIT) && !answered(conn, key, id)
            })
    }
}

/// The PR is held by `one` (none: no longer): the time it was first seen is kept for the card.
pub fn hold(ctx: &mut Ctx, key: &str, one: Option<&Listed>) -> Result<(), Failure> {
    match (one, since(ctx.conn, key)) {
        (Some(_), None) => keep::note_put(ctx.conn, SINCE, key, &ctx.now.to_string())?,
        (None, Some(_)) => keep::note_del(ctx.conn, SINCE, key)?,
        _ => {}
    }
    match one {
        Some(one) => {
            let name = if one.name.is_empty() {
                "an unnamed session"
            } else {
                &one.name
            };
            keep::note_put(ctx.conn, autofix::HELD_BY, key, name)
        }
        None => keep::note_del(ctx.conn, autofix::HELD_BY, key),
    }
}

/// The fix session takes the PR from its holder at `ctx.now`: the hold ends for the clock (once per stay).
pub fn take(ctx: &mut Ctx, key: &str, stay: i64) -> Result<(), Failure> {
    let kept = keep::note_get(ctx.conn, autofix::TAKEN, key)?.and_then(|at| at.parse::<i64>().ok());
    if kept.is_some_and(|at| at >= stay) {
        return Ok(());
    }
    keep::note_put(ctx.conn, autofix::TAKEN, key, &ctx.now.to_string())
}

/// Tell `one` the open items it was not told yet, once each.
pub fn tell(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    key: &str,
    (picture, open): (&Picture, &Open),
    one: &Listed,
) {
    let new: Vec<String> = open_ids(open)
        .into_iter()
        .filter(|id| told(ctx.conn, key, id).is_none())
        .collect();
    if new.is_empty() {
        return;
    }
    let text = message::work(ctx, key, picture, &open.clone().only(&new, picture), None)
        + &answer(
            Held {
                conn: ctx.conn,
                key,
                ticket: &picture.ticket,
            }
            .takes(),
        );
    let now = ctx.now.to_string();
    for id in &new {
        if let Err(why) = keep::note_put(ctx.conn, TOLD, &format!("{key}/{id}"), &now) {
            return log::action(&format!("{key}: {}", why.line));
        }
    }
    if let Err(why) = messenger::send(state_dir, one, &text) {
        log::action(&format!("{key}: {} was not told: {why}", one.name));
        for id in &new {
            let _ = keep::note_del(ctx.conn, TOLD, &format!("{key}/{id}"));
        }
    }
}
