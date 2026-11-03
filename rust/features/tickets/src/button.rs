//! A row's one button: Start on a ticket of yours that nothing is on, Resume on one you stopped, none otherwise. Both
//! press `start` (a stopped ticket's Start is its Resume). Nothing is on a ticket when it has no PR in any state, no
//! kept step and no session of PR Watch's; the branches on origin are looked at when Start is pressed.
use prw_core::store::Connection;
use prw_sessions::record;
use serde_json::{json, Value};

use crate::read;

fn button(label: &str) -> Value {
    json!({"label": label, "act": "start", "primary": false})
}

/// True when no session of PR Watch's has ever worked on `key`.
pub fn no_session(conn: &Connection, key: &str) -> bool {
    record::all(conn).is_ok_and(|all| all.iter().all(|one| one.key != key))
}

/// The row's button, `null` for none. `step` is its kept step's state, `has_pr` that a PR of yours names it in any
/// state, `head` that it is a story with subtasks (its subtasks are started, never the story).
pub fn of(
    conn: &Connection,
    row: &Value,
    step: Option<&str>,
    (has_pr, head): (bool, bool),
) -> Value {
    if row["mine"] != true || head || read::done(row) {
        return Value::Null;
    }
    let startable = row["category"] == read::TODO || row["category"] == read::PROGRESS;
    match step {
        Some("stopped") => button("Resume"),
        None if startable && !has_pr && no_session(conn, row["key"].as_str().unwrap_or("")) => {
            button("Start")
        }
        _ => Value::Null,
    }
}
