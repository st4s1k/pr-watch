use prw_core::jirarest::JiraRest;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep};
use serde_json::{json, Map, Value};

use crate::statuses::Statuses;
use crate::{path, read};

const KEY: &str = "tickets-board-columns";
const AGILE: &str = "/rest/agile/1.0";

pub(crate) struct Columns(Vec<Vec<String>>);

impl std::ops::Deref for Columns {
    type Target = [Vec<String>];

    fn deref(&self) -> &[Vec<String>] {
        &self.0
    }
}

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
        jira: &dyn JiraRest,
        sprint: i64,
        now: i64,
    ) -> Option<Self> {
        let board =
            jira.get(&format!("{AGILE}/sprint/{sprint}")).ok()?["originBoardId"].as_i64()?;
        let config = jira
            .get(&format!("{AGILE}/board/{board}/configuration"))
            .ok()?;
        let names = Statuses {
            state_dir,
            jira: Some(jira),
        }
        .names_by_id(conn, now);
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

    pub(crate) fn of_sprint(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &dyn JiraRest,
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

    pub(crate) fn kept_of(conn: &Connection, sprint: &str) -> Option<Self> {
        serde_json::from_value(Self::kept(conn)[sprint]["columns"].clone())
            .ok()
            .map(Self)
    }

    pub(crate) fn follow(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &dyn JiraRest,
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

    pub(crate) fn for_key(
        state_dir: &StateDir,
        conn: &mut Connection,
        jira: &dyn JiraRest,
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

    fn place(&self, status: &str) -> Option<usize> {
        self.iter().position(|column| {
            column
                .iter()
                .any(|name| path::plain(name) == path::plain(status))
        })
    }

    pub(crate) fn category_of<'a>(cats: &'a Map<String, Value>, name: &str) -> &'a str {
        cats.iter()
            .find(|(known, _)| path::plain(known) == path::plain(name))
            .and_then(|(_, key)| key.as_str())
            .unwrap_or("")
    }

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
