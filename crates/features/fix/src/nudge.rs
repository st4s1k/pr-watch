//! The one reminder: a session told its work that has not read an item in ten minutes hears of it once more, and the
//! card says when ("nudged"). A session told again starts over. Not sent while you stopped telling it, or while a
//! prompt in its window holds it: it cannot answer before you do.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock::stamp, keep};
use prw_sessions::record::Record;

use crate::tell::{Tell, TOLD, TOLD_AT};
use crate::Error;

/// Seconds a session has to answer before it is reminded.
const AFTER: i64 = 10 * 60;
/// The note of a reminder (key: `<pr>/<item id>`): `<when it was told>:<when it was reminded>`.
pub(crate) const NUDGED: &str = "nudged";

/// The reminder of a session's unread items.
pub(crate) struct Nudge;

impl Nudge {
    fn read(conn: &Connection, key: &str, id: &str) -> bool {
        keep::Keep::on(conn)
            .note_get("read", &format!("{key}/{id}"))
            .is_ok_and(|at| at.is_some())
    }

    /// When the item was reminded of the telling at `told`, if it was.
    pub fn when(conn: &Connection, key: &str, id: &str, told: i64) -> Option<i64> {
        let kept = keep::Keep::on(conn)
            .note_get(NUDGED, &format!("{key}/{id}"))
            .ok()??;
        let (at, reminded) = kept.split_once(':')?;
        (at.parse::<i64>().ok()? == told)
            .then(|| reminded.parse().ok())
            .flatten()
    }

    pub(crate) fn words(ids: &[&str], told: i64) -> String {
        let ids: Vec<&str> = ids
            .iter()
            .map(|id| id.split('@').next().unwrap_or(id))
            .collect();
        let (items, verb) = match ids.as_slice() {
            [one] => (one.to_string(), "waits"),
            [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "wait"),
            [] => (String::new(), "wait"),
        };
        format!(
            "PR Watch: {items} {verb} for your answer since {} (UTC). Answer now, one command each: `prw ack`, or `prw settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).",
            &stamp(told)[11..16]
        )
    }

    /// Remind `session` of the open items (`open`: their ids) it was told and has not read, once per telling.
    pub fn run(
        conn: &mut Connection,
        state_dir: &StateDir,
        now: i64,
        key: &str,
        session: &Record,
        open: &str,
    ) -> Result<(), Error> {
        if session.event == "approval" || Tell::of(&session.id, key).stopped(conn) {
            return Ok(());
        }
        let note = format!("{}/{key}", session.id);
        let get = |kind: &str| keep::Keep::on(conn).note_get(kind, &note).ok().flatten();
        let Some(told) = get(TOLD_AT).and_then(|at| at.parse::<i64>().ok()) else {
            return Ok(());
        };
        let heard = get(TOLD).unwrap_or_default();
        let due: Vec<&str> = open
            .split(',')
            .filter(|id| !id.is_empty() && heard.split(',').any(|one| one == *id))
            .filter(|id| !Self::read(conn, key, id) && Self::when(conn, key, id, told).is_none())
            .collect();
        if due.is_empty() || now - told < AFTER {
            return Ok(());
        }
        let text = Self::words(&due, told) + " At 20 minutes the card turns red.";
        Tell::send(state_dir, session, &text)?;
        for id in due {
            keep::Keep::on(conn).note_put(
                NUDGED,
                &format!("{key}/{id}"),
                &format!("{told}:{now}"),
            )?;
        }
        Ok(())
    }
}
