//! The map of a story, GET /api/map?ticket=<story>: a row per subtask (yours then the others'), each with the step kept
//! for it, "not started" when it has none, and "Done" when Jira closed it though PR Watch never started it. The page draws each subtask's key under its step in the diagram.
use prw_core::clock;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::read::Read;
use crate::ticket::Ticket;
use crate::{family, read, step};

const NOT_STARTED: &str = "not started";
/// The state a subtask Jira closed shows without a step, as a delivered one does (ticket-states.md, row 12).
const CLOSED: &str = "Done";

/// The map of the story `story`.
pub struct StoryMap<'a> {
    pub story: &'a str,
}

impl StoryMap<'_> {
    /// {"ok", "story", "title", "subtasks": [{"key", "title", "state", "label", "since", "running"}]}; none when `key` is no story of
    /// the kept read or no subtask of it has a step kept.
    pub fn of(&self, conn: &Connection) -> Option<Value> {
        let key = self.story;
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let head = rows.iter().find(|row| row["key"] == key)?;
        let table = step::table();
        let subtasks: Vec<(bool, Value)> = family::all(&rows)
            .remove(key)?
            .iter()
            .map(|sub| {
                let ticket = Ticket::of(conn, sub);
                let word = ticket
                    .has_step()
                    .then(|| table.state(ticket.id()))
                    .flatten()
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
                        "running": !ticket.sessions(conn).is_empty(),
                        "since": ticket.since().map(clock::stamp)}),
                )
            })
            .collect();
        subtasks.iter().any(|(started, _)| *started).then(|| {
            let subtasks: Vec<Value> = subtasks.into_iter().map(|(_, one)| one).collect();
            json!({"ok": true, "story": key, "title": head["title"].as_str().unwrap_or(""), "subtasks": subtasks})
        })
    }
}
