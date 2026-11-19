//! The order of a board's columns, Jira's own order of statuses (its workflow is closed to us, the board is open):
//! `/rest/agile/1.0/board/<id>/configuration`, each column's statuses by name, kept a day in `pr-watch.db` per sprint.
//! A ticket at or past a move's target has nothing left to move.

use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep};
use serde_json::{json, Map, Value};

use crate::statuses::Statuses;
use crate::{path, read};

const KEY: &str = "tickets-board-columns";
const AGILE: &str = "/rest/agile/1.0";

/// The columns of a board, in Jira's order, each with its status names.
pub(crate) struct Columns(Vec<Vec<String>>);

impl std::ops::Deref for Columns {
    type Target = [Vec<String>];

    fn deref(&self) -> &[Vec<String>] {
        &self.0
    }
}

/// The row whose sprint a ticket is in: a subtask's story (its own row when the read has none), else the ticket.
fn target<'a>(row: &'a Value, rows: &[&'a Value]) -> &'a Value {
    match row["parent"]["key"].as_str() {
        Some(story) => rows.iter().find(|one| one["key"] == story).unwrap_or(&row),
        None => row,
    }
}

impl FromIterator<Vec<String>> for Columns {
    fn from_iter<T: IntoIterator<Item = Vec<String>>>(columns: T) -> Self {
        Self(columns.into_iter().collect())
    }
}

impl Columns {
    fn kept(conn: &Connection) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    fn read(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &Jira,
        sprint: i64,
        now: i64,
    ) -> Option<Self> {
        let board =
            jira.get(&format!("{AGILE}/sprint/{sprint}")).ok()?["originBoardId"].as_i64()?;
        let config = jira
            .get(&format!("{AGILE}/board/{board}/configuration"))
            .ok()?;
        let names = Statuses { state_dir }.names_by_id(conn, now);
        let columns: Self = config["columnConfig"]["columns"]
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
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &Jira,
        sprint: i64,
        now: i64,
    ) -> Option<Self> {
        let mut all = Self::kept(conn);
        let slot = sprint.to_string();
        let young = all[&slot]["at"]
            .as_i64()
            .is_some_and(|at| now - at < clock::DAY);
        if young {
            return Self::kept_of(conn, &slot);
        }
        let columns = Self::read(state_dir, conn, jira, sprint, now)?;
        all[&slot] = json!({"at": now, "columns": columns.0});
        let _ = keep::Keep::on(conn).serve_put(KEY, &all.to_string());
        Some(columns)
    }

    /// The columns kept for `sprint`, of any age; no call to Jira.
    pub(crate) fn kept_of(conn: &Connection, sprint: &str) -> Option<Self> {
        serde_json::from_value(Self::kept(conn)[sprint]["columns"].clone())
            .ok()
            .map(Self)
    }

    /// Reads (or renews) the board of each active sprint of the read, so the page finds them kept.
    pub(crate) fn follow(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &Jira,
        read: &Value,
        now: i64,
    ) {
        let mut seen: Vec<i64> = Vec::new();
        for row in read::all(read) {
            if let Some(id) = row["sprint"]["id"]
                .as_i64()
                .filter(|_| row["sprint"]["state"] == "active")
            {
                if !seen.contains(&id) {
                    seen.push(id);
                    Self::of_sprint(state_dir, conn, jira, id, now);
                }
            }
        }
    }

    /// The columns of the board of `key`'s sprint (its story's when it has none); none for no sprint.
    pub(crate) fn for_key(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &Jira,
        read: &Value,
        key: &str,
        now: i64,
    ) -> Option<Self> {
        let rows = read::all(read);
        let row = rows.iter().find(|one| one["key"] == key)?;
        let sprint = row["sprint"]["id"]
            .as_i64()
            .or_else(|| target(row, &rows)["sprint"]["id"].as_i64())?;
        Self::of_sprint(state_dir, conn, jira, sprint, now)
    }

    /// The place of the column that holds `status`.
    fn place(&self, status: &str) -> Option<usize> {
        self.iter().position(|column| {
            column
                .iter()
                .any(|name| path::plain(name) == path::plain(status))
        })
    }

    /// The category of the status called `name` in the kept `cats` ({name: category key}); "" when unknown.
    pub(crate) fn category_of<'a>(cats: &'a Map<String, Value>, name: &str) -> &'a str {
        cats.iter()
            .find(|(known, _)| path::plain(known) == path::plain(name))
            .and_then(|(_, key)| key.as_str())
            .unwrap_or("")
    }

    /// Where `status` (of `category`) stands in Jira's order: (its column, its place in it). A status on no column goes
    /// after the last column holding a status of its category; with none, after every column, by category.
    pub(crate) fn rank(
        &self,
        cats: &Map<String, Value>,
        status: &str,
        category: &str,
    ) -> (usize, usize) {
        if let Some(at) = self.place(status) {
            let inside = self[at]
                .iter()
                .position(|name| path::plain(name) == path::plain(status));
            return (at, inside.unwrap_or(0));
        }
        let last = self.iter().rposition(|column| {
            column
                .iter()
                .any(|name| Self::category_of(cats, name) == category)
        });
        match last {
            Some(at) => (at, usize::MAX),
            None => (
                usize::MAX,
                [read::TODO, read::PROGRESS, read::DONE]
                    .iter()
                    .position(|one| *one == category)
                    .unwrap_or(3),
            ),
        }
    }

    /// `names` in the order of the newest kept board; as given when none is kept.
    pub(crate) fn in_order(conn: &Connection, names: Vec<String>) -> Vec<String> {
        let all = Self::kept(conn);
        let newest = all
            .as_object()
            .into_iter()
            .flatten()
            .max_by_key(|(_, one)| one["at"].as_i64().unwrap_or(0))
            .and_then(|(_, one)| serde_json::from_value(one["columns"].clone()).ok())
            .map(Self);
        let Some(columns) = newest else {
            return names;
        };
        let cats = Statuses::categories(conn);
        let mut names = names;
        names.sort_by_key(|name| columns.rank(&cats, name, Self::category_of(&cats, name)));
        names
    }

    /// Whether a ticket in `status` (of `category`) has nothing left to move to `target`: it is done, or its column is the
    /// target's or a later one. A status on no column, no board or a failed read: false, ask as before.
    pub(crate) fn passed(
        columns: Option<&Self>,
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
        matches!((columns.place(status), columns.place(target)), (Some(at), Some(goal)) if at >= goal)
    }
}

#[cfg(test)]
#[path = "tests/columns.rs"]
mod tests;
