use std::collections::HashMap;

use prw_store::store::Connection;
use serde_json::Value;

use crate::read;
use crate::ticket::Ticket;
use crate::triage::Triage;

pub const ENDED: [&str; 7] = [
    "pr",
    "finishing",
    "local",
    "moving_jira",
    "your_call",
    "done",
    "over",
];

pub struct Needs(HashMap<String, Vec<String>>);

impl std::ops::Deref for Needs {
    type Target = HashMap<String, Vec<String>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Needs {
    pub fn of(conn: &Connection, rows: &[&Value]) -> Self {
        let mut after = Triage::after(conn);
        Self(
            rows.iter()
                .filter_map(|row| {
                    let key = row["key"].as_str()?;
                    let mut list: Vec<String> = row["blockedBy"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|one| one.as_str().map(String::from))
                        .collect();
                    for one in after.remove(key).unwrap_or_default() {
                        if !list.contains(&one) {
                            list.push(one);
                        }
                    }
                    (!list.is_empty()).then(|| (key.to_string(), list))
                })
                .collect(),
        )
    }

    fn ordered<'a>(&self, keys: Vec<&'a str>) -> Vec<&'a str> {
        let mut known = keys;
        let mut taken = Vec::new();
        while !known.is_empty() {
            let free = known.iter().position(|key| {
                !self.get(*key).is_some_and(|list| {
                    list.iter()
                        .any(|one| one != key && known.contains(&one.as_str()))
                })
            });
            taken.push(known.remove(free.unwrap_or(0)));
        }
        taken
    }

    pub fn blocker<'a>(
        &self,
        rows: &[&'a Value],
        steps: &HashMap<String, Ticket>,
        key: &str,
    ) -> Option<&'a str> {
        let own = rows.iter().find(|row| row["key"] == key)?;
        if own["subtask"] != true {
            return None;
        }
        let parent = own["parent"]["key"].as_str()?;
        let waiting: Vec<&str> = rows
            .iter()
            .filter(|row| {
                row["subtask"] == true
                    && row["parent"]["key"] == parent
                    && (row["mine"] == true || row["key"] == key)
            })
            .filter(|row| {
                let kept = steps.get(row["key"].as_str().unwrap_or(""));
                row["key"] == key
                    || (!read::done(row)
                        && !kept.is_some_and(|ticket| ENDED.contains(&ticket.id())))
            })
            .filter_map(|row| row["key"].as_str())
            .collect();
        self.ordered(waiting)
            .first()
            .copied()
            .filter(|first| *first != key)
    }

    pub fn turns<'a>(&self, rows: &[&'a Value], story: &str) -> Vec<&'a str> {
        let mine = rows
            .iter()
            .filter(|row| {
                row["subtask"] == true && row["parent"]["key"] == story && row["mine"] == true
            })
            .filter_map(|row| row["key"].as_str())
            .collect();
        self.ordered(mine)
    }
}
