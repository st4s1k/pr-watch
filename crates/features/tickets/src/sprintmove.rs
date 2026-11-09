//! Start on a ticket of a future sprint moves it into the active sprint of the same board (the maintainer, 2026-10-23),
//! so Plan by itself, which takes only tickets of an active sprint, and the sprint heading agree. A subtask moves its
//! story. No active sprint on that board: no move. A failed call goes to Errors and does not hold the start; the check
//! tries again for every started ticket still in a future sprint.
use std::path::Path;

use prw_core::jira::{Fail, Jira};
use prw_core::store::Connection;
use prw_errors::Report;
use serde_json::{json, Value};

use crate::read;
use crate::ticket::Ticket;

pub(crate) const AGILE: &str = "/rest/agile/1.0";
const SOURCE: &str = "tickets";

fn what(key: &str) -> String {
    format!("{key}: its move into the active sprint failed")
}

/// The row that moves: a subtask's story (its own row when the read has none), else the ticket.
pub(crate) fn target<'a>(row: &'a Value, rows: &[&'a Value]) -> &'a Value {
    match row["parent"]["key"].as_str() {
        Some(story) => rows.iter().find(|one| one["key"] == story).unwrap_or(&row),
        None => row,
    }
}

/// `row` (or its story) added to its board's active sprint when its sprint is a future one; no call otherwise.
fn into_active(jira: &Jira, row: &Value, rows: &[&Value]) -> Result<bool, Fail> {
    let moving = target(row, rows);
    let sprint = &moving["sprint"];
    let Some(id) = sprint["id"]
        .as_i64()
        .filter(|_| sprint["state"] == "future")
    else {
        return Ok(false);
    };
    let Some(board) = jira.get(&format!("{AGILE}/sprint/{id}"))?["originBoardId"].as_i64() else {
        return Ok(false);
    };
    let active = jira.get(&format!("{AGILE}/board/{board}/sprint?state=active"))?;
    let Some(now) = active["values"][0]["id"].as_i64() else {
        return Ok(false);
    };
    jira.post(
        &format!("{AGILE}/sprint/{now}/issue"),
        &json!({"issues": [moving["key"]]}),
    )?;
    Ok(true)
}

/// The move for Start and for each check after it; true when the ticket moved. A failed call is in Errors, a call that
/// works takes it away.
pub fn attempt(state_dir: &Path, jira: &Jira, row: &Value, rows: &[&Value]) -> bool {
    let key = row["key"].as_str().unwrap_or("");
    match into_active(jira, row, rows) {
        Ok(moved) => {
            prw_errors::recovered(state_dir, &format!("{SOURCE}:sprint:{key}"));
            moved
        }
        Err(fail) => {
            let mut error = Report::new(&format!("{SOURCE}:sprint:{key}"), "warning", &what(key));
            error.detail = Some(fail.to_string());
            error.fix_hint = Some("It is tried again at the next check.".into());
            prw_errors::report(state_dir, &error);
            false
        }
    }
}

/// After each read: a started ticket still in a future sprint (its Start's move failed) is moved again.
pub fn follow(state_dir: &Path, conn: &Connection, jira: &Jira, data: &Value) -> Vec<String> {
    let rows = read::all(data);
    let steps = Ticket::with_steps(conn, &rows);
    let mut lines = Vec::new();
    for row in &rows {
        let key = row["key"].as_str().unwrap_or("");
        let future = target(row, &rows)["sprint"]["state"] == "future";
        if steps.contains_key(key)
            && future
            && !read::done(row)
            && attempt(state_dir, jira, row, &rows)
        {
            lines.push(format!("{key}: moved into the active sprint"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subtask_moves_its_story_and_a_story_its_own_row() {
        let story = json!({"key": "S-1", "sprint": {"id": 5, "state": "future"}});
        let sub = json!({"key": "S-2", "parent": {"key": "S-1"}, "sprint": null});
        let rows = [&story, &sub];
        assert_eq!(target(&sub, &rows)["key"], "S-1");
        assert_eq!(target(&story, &rows)["key"], "S-1");
        let orphan = json!({"key": "S-3", "parent": {"key": "S-9"}});
        assert_eq!(target(&orphan, &[&orphan])["key"], "S-3");
    }
}
