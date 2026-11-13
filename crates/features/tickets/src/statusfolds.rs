//! The status folds under an active sprint on My tickets: which statuses, in Jira's board order, and which start open
//! (every one up to Settings › Tickets › "Open groups up to").
use prw_core::config::Settings;
use std::collections::HashMap;

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{Map, Value};

use crate::columns::{self, Columns};
use crate::{path, read, statuses};

const FIRST: &str = "Pending";
const CATEGORIES: [&str; 3] = [read::TODO, read::PROGRESS, read::DONE];

pub(crate) struct Folds {
    boards: HashMap<String, Columns>,
    cats: Map<String, Value>,
    up_to: String,
}

fn by_category(category: &str) -> usize {
    CATEGORIES
        .iter()
        .position(|one| *one == category)
        .unwrap_or(CATEGORIES.len())
}

impl Folds {
    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Folds {
            boards: HashMap::new(),
            cats: Map::new(),
            up_to: FIRST.into(),
        }
    }

    /// The boards kept for the read's active sprints, the kept status categories and the picker's status.
    pub(crate) fn kept(state_dir: &StateDir, conn: &Connection, read: &Value) -> Self {
        let mut boards = HashMap::new();
        for row in read::all(read) {
            let sprint = &row["sprint"];
            if let Some(id) = sprint["id"]
                .as_i64()
                .filter(|_| sprint["state"] == "active")
            {
                if let Some(columns) = columns::kept_of(conn, &id.to_string()) {
                    boards.insert(id.to_string(), columns);
                }
            }
        }
        let up_to = Settings::of(state_dir).setting("tickets")["open_up_to"]
            .as_str()
            .map(str::trim)
            .filter(|one| !one.is_empty())
            .unwrap_or(FIRST)
            .to_string();
        Folds {
            boards,
            cats: statuses::categories(conn),
            up_to,
        }
    }

    /// The (status, category) pairs `seen` in `sprint`, once each, in the board's order, each with whether its fold
    /// starts open. No board kept: by category, first seen first, the done ones folded.
    pub(crate) fn order(&self, sprint: &str, seen: &[(String, String)]) -> Vec<(String, bool)> {
        let mut pairs: Vec<&(String, String)> = Vec::new();
        for pair in seen {
            if !pairs
                .iter()
                .any(|one| path::plain(&one.0) == path::plain(&pair.0))
            {
                pairs.push(pair);
            }
        }
        let open_if_not_done = |category: &str| category != read::DONE;
        let Some(columns) = self.boards.get(sprint) else {
            pairs.sort_by_key(|(_, category)| by_category(category));
            return pairs
                .into_iter()
                .map(|(status, category)| (status.clone(), open_if_not_done(category)))
                .collect();
        };
        let known = !columns::category_of(&self.cats, &self.up_to).is_empty()
            || columns
                .iter()
                .flatten()
                .any(|name| path::plain(name) == path::plain(&self.up_to));
        let limit = columns::rank(
            columns,
            &self.cats,
            &self.up_to,
            columns::category_of(&self.cats, &self.up_to),
        );
        let rank = |(status, category): &(String, String)| {
            columns::rank(columns, &self.cats, status, category)
        };
        pairs.sort_by_key(|pair| rank(pair));
        pairs
            .into_iter()
            .map(|pair| {
                let open = if known {
                    rank(pair) <= limit
                } else {
                    open_if_not_done(&pair.1)
                };
                (pair.0.clone(), open)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/statusfolds.rs"]
mod tests;
