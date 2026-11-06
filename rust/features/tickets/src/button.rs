//! A row's one button: Start on a ticket of yours that nothing is on, Resume on one you stopped or whose session ended,
//! none otherwise. Both press `start` (a stopped or ended ticket's Start is its Resume). Nothing is on a ticket when it has no PR in any state, no
//! kept step, no session of PR Watch's, no teammate's PR and no branch on origin that names it (as the check last saw
//! them; Start looks at the branches again when it is pressed).
use std::path::Path;

use prw_core::store::Connection;
use prw_sessions::record;
use serde_json::{json, Value};

use crate::{ended, read, who};

fn button(label: &str) -> Value {
    json!({"label": label, "act": "start", "primary": false})
}

/// True when no plan, build or session of yours (Start in my session) has ever worked on `key`: a review of a
/// teammate's PR that names it is no work on the ticket.
pub fn no_session(conn: &Connection, key: &str) -> bool {
    record::all(conn).is_ok_and(|all| {
        all.iter()
            .all(|one| one.key != key || !["plan", "build", "mine"].contains(&one.kind.as_str()))
    })
}

/// True when nothing is on `key`: no PR of yours in any state, no session of PR Watch's, no teammate's PR and no branch
/// on origin (as the check last saw them).
pub fn nobody(conn: &Connection, key: &str, has_pr: bool) -> bool {
    !has_pr && no_session(conn, key) && who::line(conn, key).is_none()
}

/// The row's button, `null` for none. `step` is its kept step's state, `has_pr` that a PR of yours names it in any
/// state, `head` that it is a story with subtasks (its subtasks are started, never the story).
pub fn of(
    state_dir: &Path,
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
        Some(_) if ended::of(state_dir, conn, row["key"].as_str().unwrap_or("")).is_some() => {
            button("Resume")
        }
        None if startable && nobody(conn, row["key"].as_str().unwrap_or(""), has_pr) => {
            button("Start")
        }
        _ => Value::Null,
    }
}
