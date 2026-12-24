use std::collections::{HashMap, HashSet};

use prw_store::store::Db;
use serde_json::Value;

use crate::children::Children;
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
    pub fn of(conn: &Db, rows: &[&Value]) -> Self {
        let mut after = Triage::after(conn);
        Self(
            rows.iter()
                .filter_map(|row| {
                    let key = row["key"].as_str()?;
                    let mut list: Vec<String> = read::blockers(row).map(String::from).collect();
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
        children: &Children<'a>,
        steps: &HashMap<String, Ticket>,
        key: &str,
    ) -> Option<&'a str> {
        let own = children.row(key)?;
        if own["subtask"] != true {
            return None;
        }
        let parent = own["parent"]["key"].as_str()?;
        let waiting: Vec<&str> = children
            .under(parent)
            .iter()
            .copied()
            .filter(|row| row["subtask"] == true && (row["mine"] == true || row["key"] == key))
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

    pub fn would_cycle(&self, key: &str, siblings: &[&str]) -> bool {
        let mut seen = HashSet::new();
        let mut stack: Vec<&str> = siblings.to_vec();
        while let Some(one) = stack.pop() {
            if one == key {
                return true;
            }
            if !seen.insert(one) {
                continue;
            }
            if let Some(deps) = self.0.get(one) {
                for dep in deps {
                    stack.push(dep.as_str());
                }
            }
        }
        false
    }

    pub fn turns<'a>(&self, children: &Children<'a>, story: &str) -> Vec<&'a str> {
        let mine = children
            .under(story)
            .iter()
            .copied()
            .filter(|row| row["subtask"] == true && row["mine"] == true)
            .filter_map(|row| row["key"].as_str())
            .collect();
        self.ordered(mine)
    }
}
