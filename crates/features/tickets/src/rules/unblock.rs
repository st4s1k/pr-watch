use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unblock {
    Cleared(Vec<String>),
    Subtask(Vec<String>),
    BlockerPr(Vec<String>),
    ManualClear,
}

impl Unblock {
    pub fn why(&self) -> String {
        match self {
            Unblock::Cleared(keys) => format!("blocker {} is done", keys.join(", ")),
            Unblock::Subtask(keys) => format!("subtask {} is unblocked", keys.join(", ")),
            Unblock::BlockerPr(keys) => format!("blocker {} has its PR merged", keys.join(", ")),
            Unblock::ManualClear => "Jira no longer holds it".to_string(),
        }
    }

    pub fn clears_by_itself(&self) -> bool {
        matches!(self, Unblock::Cleared(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockerLink<'a> {
    pub key: &'a str,
    pub cleared: bool,
    pub pr_merged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnblockRow<'a> {
    pub key: &'a str,
    pub parent: Option<&'a str>,
    pub done: bool,
    pub held: bool,
    pub links: Vec<BlockerLink<'a>>,
}

impl UnblockRow<'_> {
    fn open_links(&self) -> impl Iterator<Item = &BlockerLink<'_>> {
        self.links.iter().filter(|link| !link.cleared)
    }

    fn all_cleared(&self) -> bool {
        !self.links.is_empty() && self.open_links().next().is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    Held,
    Told(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen(BTreeMap<String, Mark>);

impl Seen {
    pub fn unblocked(&self, key: &str) -> Option<&str> {
        match self.0.get(key) {
            Some(Mark::Told(why)) => Some(why),
            _ => None,
        }
    }

    fn was_held(&self, key: &str) -> bool {
        matches!(self.0.get(key), Some(Mark::Held))
    }

    fn told(&self, key: &str) -> bool {
        matches!(self.0.get(key), Some(Mark::Told(_)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub key: String,
    pub why: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct UnblockStep {
    pub told: Vec<Told>,
    pub seen: Seen,
}

pub struct Unblocks<'a> {
    pub rows: &'a [UnblockRow<'a>],
}

impl Unblocks<'_> {
    pub fn signal(&self, row: &UnblockRow<'_>) -> Option<Unblock> {
        if !row.held || row.done {
            return None;
        }
        let keys = |links: Vec<&BlockerLink<'_>>| -> Vec<String> {
            links.iter().map(|link| link.key.to_string()).collect()
        };
        if row.all_cleared() {
            return Some(Unblock::Cleared(keys(row.links.iter().collect())));
        }
        let open: Vec<&BlockerLink<'_>> = row.open_links().collect();
        if !open.is_empty() {
            return open
                .iter()
                .all(|link| link.pr_merged)
                .then(|| Unblock::BlockerPr(keys(open)));
        }
        let freed: Vec<String> = self
            .rows
            .iter()
            .filter(|child| child.parent == Some(row.key) && !child.done && child.all_cleared())
            .map(|child| child.key.to_string())
            .collect();
        (!freed.is_empty()).then_some(Unblock::Subtask(freed))
    }

    pub fn step(&self, before: &Seen) -> UnblockStep {
        let mut seen = before.clone();
        let mut told = Vec::new();
        for row in self.rows {
            let key = row.key;
            if row.done {
                seen.0.remove(key);
            } else if row.held {
                match self.signal(row) {
                    Some(signal) => {
                        if !before.told(key) {
                            told.push(Told {
                                key: key.to_string(),
                                why: signal.why(),
                            });
                        }
                        seen.0.insert(key.to_string(), Mark::Told(signal.why()));
                    }
                    None => {
                        seen.0.insert(key.to_string(), Mark::Held);
                    }
                }
            } else {
                if before.was_held(key) && row.open_links().next().is_none() {
                    told.push(Told {
                        key: key.to_string(),
                        why: Unblock::ManualClear.why(),
                    });
                }
                seen.0.remove(key);
            }
        }
        UnblockStep { told, seen }
    }
}

#[cfg(test)]
#[path = "tests/unblock.rs"]
mod tests;
