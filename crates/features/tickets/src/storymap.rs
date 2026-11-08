//! The map of a story, GET /api/map?ticket=<story>: a row per subtask (yours then the others'), each with the step kept
//! for it, "not started" when it has none, and "Done" when Jira closed it though PR Watch never started it. The page draws each subtask's key under its step in the diagram.
use prw_core::clock;
use prw_core::door;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::flow::{live_sessions_of, TABLE};
use crate::{read, step, storywork};

const NOT_STARTED: &str = "not started";
/// The state a subtask Jira closed shows without a step, as a delivered one does (ticket-states.md, row 12).
const CLOSED: &str = "Done";

/// {"ok", "story", "title", "subtasks": [{"key", "title", "state", "label", "since", "running"}]}; none when `key` is no story of
/// the kept read or no subtask of it has a step kept.
pub fn of(conn: &Connection, key: &str) -> Option<Value> {
    let data = read::kept(conn);
    let rows = read::all(&data);
    let head = rows.iter().find(|row| row["key"] == key)?;
    let table = step::table();
    let subtasks: Vec<(bool, Value)> = storywork::families(&rows)
        .remove(key)?
        .iter()
        .map(|sub| {
            let kept = door::read(conn, TABLE, sub)
                .ok()
                .flatten()
                .filter(|kept| !kept.state.is_empty());
            let word = kept
                .as_ref()
                .and_then(|kept| table.state(&kept.state))
                .map(|state| state.word);
            let row = rows.iter().find(|row| row["key"] == sub.as_str());
            let title = row.map_or("", |row| row["title"].as_str().unwrap_or(""));
            let closed = word.is_none() && row.is_some_and(|row| read::done(row));
            let shown = word.or(closed.then_some(CLOSED));
            let started = word.is_some();
            (
                started,
                json!({"key": sub, "title": title, "state": shown,
                    "label": shown.unwrap_or(NOT_STARTED),
                    "running": !live_sessions_of(conn, sub).is_empty(),
                    "since": kept.as_ref().map(|kept| clock::stamp(kept.since))}),
            )
        })
        .collect();
    subtasks.iter().any(|(started, _)| *started).then(|| {
        let subtasks: Vec<Value> = subtasks.into_iter().map(|(_, one)| one).collect();
        json!({"ok": true, "story": key, "title": head["title"].as_str().unwrap_or(""), "subtasks": subtasks})
    })
}
