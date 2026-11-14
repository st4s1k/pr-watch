//! The turns of a story's subtasks (DECISIONS "Start on a ticket: one PR Watch session per story"): a subtask waits for
//! the ones before it and starts once the one before has its PR open, not merged. The order is what each needs done
//! first (Jira's open "is blocked by" and "depends on" links, and the "after" the sorting of its story gave), then Jira's rank.
use std::collections::HashMap;

use prw_core::store::Connection;
use serde_json::Value;

use crate::ticket::Ticket;
use crate::{read, triage};

/// {ticket: the ticket}, for the ones that have a step.
pub(crate) type Steps = HashMap<String, Ticket>;
/// The steps that end a subtask's turn: its PR is open (or merged), or it is done or over.
pub const ENDED: [&str; 4] = ["pr", "finishing", "done", "over"];

/// {ticket: the tickets it needs done first}.
pub struct Needs(HashMap<String, Vec<String>>);

impl std::ops::Deref for Needs {
    type Target = HashMap<String, Vec<String>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Needs {
    /// What each ticket of `rows` needs done first: its open links ("is blocked by", "depends on") and the sorting's
    /// "after".
    pub fn of(conn: &Connection, rows: &[&Value]) -> Self {
        let mut after = triage::after(conn);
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

    /// `keys`, in Jira's rank, in the order they take their turns: one that another needs goes before it. A loop of
    /// needs goes by rank.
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

    /// The key of the sibling `key` waits for: the first in the order of its story's subtasks (yours, not Done in Jira,
    /// not ended in their step) when that is not `key` itself. Only a subtask waits: a Task or a Story under an Epic
    /// never does.
    pub fn blocker<'a>(&self, rows: &[&'a Value], steps: &Steps, key: &str) -> Option<&'a str> {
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

    /// The subtasks of yours of `story`, in the order they take their turns (the order `blocker` uses): the ones
    /// another needs first, then Jira's rank.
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
