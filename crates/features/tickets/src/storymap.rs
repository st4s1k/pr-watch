//! The map of a story, GET /api/map?ticket=<story>: a row per subtask (yours then the others'), each with the step kept
//! for it, "not started" when it has none. The page draws each subtask's key under its step in the diagram.
use prw_core::clock;
use prw_core::door;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::flow::TABLE;
use crate::{read, step, storywork};

const NOT_STARTED: &str = "not started";

/// {"ok", "story", "title", "subtasks": [{"key", "title", "state", "label", "since"}]}; none when `key` is no story of
/// the kept read or no subtask of it has a step kept.
pub fn of(conn: &Connection, key: &str) -> Option<Value> {
    let data = read::kept(conn);
    let rows = read::all(&data);
    let head = rows.iter().find(|row| row["key"] == key)?;
    let table = step::table();
    let subtasks: Vec<Value> = storywork::families(&rows)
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
            let title = rows
                .iter()
                .find(|row| row["key"] == sub.as_str())
                .map_or("", |row| row["title"].as_str().unwrap_or(""));
            json!({"key": sub, "title": title, "state": word,
                "label": word.unwrap_or(NOT_STARTED),
                "since": kept.as_ref().map(|kept| clock::stamp(kept.since))})
        })
        .collect();
    subtasks.iter().any(|one| !one["state"].is_null()).then(|| {
        json!({"ok": true, "story": key, "title": head["title"].as_str().unwrap_or(""), "subtasks": subtasks})
    })
}
