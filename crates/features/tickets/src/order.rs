use std::collections::{HashMap, HashSet};

use prw_store::store::Db;
use serde_json::Value;

use crate::children::Children;
use crate::read;
use crate::ticket::Ticket;
use crate::triage::Triage;

pub const ACTIVE: [&str; 6] = [
    "read",
    "plan",
    "plan_ready",
    "build",
    "test",
    "waiting_for_gate",
];

pub const ENDED: [&str; 7] = [
    "pr",
    "finishing",
    "local",
    "moving_jira",
    "your_call",
    "done",
    "over",
];

pub struct Needs {
    all: HashMap<String, Vec<String>>,
    after: HashMap<String, Vec<String>>,
}

impl std::ops::Deref for Needs {
    type Target = HashMap<String, Vec<String>>;

    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

impl Needs {
    pub fn of(conn: &Db, rows: &[&Value]) -> Self {
        let mut raw_after = Triage::after(conn);
        let mut all = HashMap::new();
        let mut after = HashMap::new();
        for row in rows {
            let Some(key) = row["key"].as_str() else {
                continue;
            };
            let mut list: Vec<String> = read::blockers(row).map(String::from).collect();
            let siblings = raw_after.remove(key).unwrap_or_default();
            for one in &siblings {
                if !list.contains(one) {
                    list.push(one.clone());
                }
            }
            if !siblings.is_empty() {
                after.insert(key.to_string(), siblings);
            }
            if !list.is_empty() {
                all.insert(key.to_string(), list);
            }
        }
        Self { all, after }
    }

    pub fn open_dependency<'a>(
        &'a self,
        children: &Children<'a>,
        steps: &HashMap<String, Ticket>,
        key: &str,
    ) -> Option<&'a str> {
        let own = children.row(key)?;
        if let Some(dep) = read::blockers(own)
            .find(|dep| *dep != key && !children.row(dep).is_some_and(read::done))
        {
            return Some(dep);
        }
        self.after.get(key)?.iter().map(String::as_str).find(|dep| {
            *dep != key
                && children.row(dep).is_some_and(|row| !read::done(row))
                && !steps
                    .get(*dep)
                    .is_some_and(|ticket| ENDED.contains(&ticket.id()))
        })
    }

    pub fn active_sibling<'a>(
        children: &Children<'a>,
        steps: &HashMap<String, Ticket>,
        key: &str,
    ) -> Option<&'a str> {
        let own = children.row(key)?;
        let parent = prw_store::claimed::story_in(own)?;
        children
            .under(parent)
            .iter()
            .copied()
            .filter(|row| row["subtask"] == true && !read::done(row))
            .filter_map(|row| row["key"].as_str())
            .find(|sibling| {
                *sibling != key
                    && steps
                        .get(*sibling)
                        .is_some_and(|ticket| ACTIVE.contains(&ticket.id()))
            })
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
            if let Some(deps) = self.all.get(one) {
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
