use prw_core::sessions::Sessions;
use prw_sessions::record::Record;
use prw_sessions::sender::Sender;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock::stamp;
use prw_types::statedir::StateDir;

use crate::tell::{Tell, TOLD, TOLD_AT};
use crate::Error;

const AFTER: i64 = 10 * 60;
pub(crate) const NUDGED: &str = "nudged";

pub(crate) struct Nudge;

impl Nudge {
    fn read(conn: &Connection, key: &str, id: &str) -> bool {
        keep::Keep::on(conn)
            .note_get("read", &format!("{key}/{id}"))
            .is_ok_and(|at| at.is_some())
    }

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
            "PR Watch: {items} {verb} for your answer since {} (UTC). Answer now, one command each: `ticket-workflow ack`, or `ticket-workflow settled <repo> <pr> <id> <outcome>` (fixed, no-code, no-change, not-mine).",
            &stamp(told)[11..16]
        )
    }

    pub fn run(
        conn: &mut Connection,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        now: i64,
        key: &str,
        session: &Record,
        open: &str,
    ) -> Result<(), Error> {
        if session.event == "approval"
            || session.line.for_a_person()
            || Tell::of(session.id.as_str(), key).stopped(conn)
        {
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
        Sender::new(state_dir, sessions).send(session, &text)?;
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

#[cfg(test)]
#[path = "tests/nudge.rs"]
mod tests;
