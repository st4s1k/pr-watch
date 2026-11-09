//! The order of a board's columns, Jira's own order of statuses (its workflow is closed to us, the board is open):
//! `/rest/agile/1.0/board/<id>/configuration`, each column's statuses by name, kept a day in `pr-watch.db` per sprint.
//! A ticket at or past a move's target has nothing left to move.
use std::path::Path;

use prw_core::jira::Jira;
use prw_core::store::Connection;
use prw_core::{clock, keep};
use serde_json::{json, Value};

use crate::sprintmove::{target, AGILE};
use crate::{path, read, statuses};

const KEY: &str = "tickets-board-columns";

pub(crate) type Columns = Vec<Vec<String>>;

fn kept(conn: &Connection) -> Value {
    keep::serve_get(conn, KEY)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

fn read_columns(
    state_dir: &Path,
    conn: &mut Connection,
    jira: &Jira,
    sprint: i64,
    now: i64,
) -> Option<Columns> {
    let board = jira.get(&format!("{AGILE}/sprint/{sprint}")).ok()?["originBoardId"].as_i64()?;
    let config = jira
        .get(&format!("{AGILE}/board/{board}/configuration"))
        .ok()?;
    let names = statuses::names_by_id(state_dir, conn, now);
    let columns: Columns = config["columnConfig"]["columns"]
        .as_array()?
        .iter()
        .map(|column| {
            column["statuses"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|one| names.get(one["id"].as_str()?)?.as_str().map(String::from))
                .collect()
        })
        .collect();
    columns
        .iter()
        .any(|column| !column.is_empty())
        .then_some(columns)
}

/// The columns of `sprint`'s board, in order, each with its status names: as kept when under a day old, else read.
/// A failed call or no names: none, nothing kept, read again at the next check.
pub(crate) fn of_sprint(
    state_dir: &Path,
    conn: &mut Connection,
    jira: &Jira,
    sprint: i64,
    now: i64,
) -> Option<Columns> {
    let mut all = kept(conn);
    let slot = sprint.to_string();
    let young = all[&slot]["at"]
        .as_i64()
        .is_some_and(|at| now - at < clock::DAY);
    if young {
        return serde_json::from_value(all[&slot]["columns"].clone()).ok();
    }
    let columns = read_columns(state_dir, conn, jira, sprint, now)?;
    all[&slot] = json!({"at": now, "columns": columns});
    let _ = keep::serve_put(conn, KEY, &all.to_string());
    Some(columns)
}

/// The columns of the board of `key`'s sprint (its story's when it has none); none for no sprint.
pub(crate) fn for_key(
    state_dir: &Path,
    conn: &mut Connection,
    jira: &Jira,
    read: &Value,
    key: &str,
    now: i64,
) -> Option<Columns> {
    let rows = read::all(read);
    let row = rows.iter().find(|one| one["key"] == key)?;
    let sprint = row["sprint"]["id"]
        .as_i64()
        .or_else(|| target(row, &rows)["sprint"]["id"].as_i64())?;
    of_sprint(state_dir, conn, jira, sprint, now)
}

/// The place of the column that holds `status`.
fn place(columns: &[Vec<String>], status: &str) -> Option<usize> {
    columns.iter().position(|column| {
        column
            .iter()
            .any(|name| path::plain(name) == path::plain(status))
    })
}

/// Whether a ticket in `status` (of `category`) has nothing left to move to `target`: it is done, or its column is the
/// target's or a later one. A status on no column, no board or a failed read: false, ask as before.
pub(crate) fn passed(
    columns: Option<&[Vec<String>]>,
    status: &str,
    category: &str,
    target: &str,
) -> bool {
    if category == read::DONE {
        return true;
    }
    let Some(columns) = columns else {
        return false;
    };
    matches!((place(columns, status), place(columns, target)), (Some(at), Some(goal)) if at >= goal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passed_by_column_order() {
        let columns: Columns = ["Pending", "Ready to Test", "Verified on Dev"]
            .iter()
            .map(|name| vec![name.to_string()])
            .collect();
        let check = |status, category| passed(Some(&columns), status, category, "Ready to Test");
        assert!(check("Pending", "done"));
        assert!(check("Verified on Dev", "indeterminate"));
        assert!(check("Ready to Test", "indeterminate"));
        assert!(!check("Pending", "indeterminate"));
        assert!(!check("Blocked", "indeterminate"));
        assert!(!passed(
            None,
            "Verified on Dev",
            "indeterminate",
            "Ready to Test"
        ));
    }
}
