use std::collections::HashMap;

use prw_pr::autofix;
use prw_sessions::unreached::Unreached;
use prw_store::decision::{Change, Decision};
use prw_types::clock::stamp;
use prw_types::uncounted;

use crate::holder::{SINCE, WAIT};
use crate::nudge::NUDGED;

pub struct TellItemSnap {
    pub id: String,
    pub told_at: Option<i64>,
    pub answered: bool,
    pub nudged: bool,
}

pub struct NudgeItem {
    pub id: String,
    pub told_at: i64,
}

pub struct NudgeSnap {
    pub key: String,
    pub for_person: bool,
    pub stopped: bool,
    pub items: Vec<NudgeItem>,
    pub now: i64,
    pub after: i64,
}

pub struct HolderRule;

impl HolderRule {
    pub fn answer_words(takes: bool, commands: &str) -> String {
        if takes {
            format!(" Answer within 10 minutes{commands} No answer, and PR Watch's own session takes the PR.")
        } else {
            format!(" Answer{commands}")
        }
    }

    pub fn decide_hold(
        key: &str,
        held: bool,
        since: Option<i64>,
        stay: i64,
        now: i64,
    ) -> Decision<()> {
        let change = match (held, since) {
            (true, existing) if existing.is_none_or(|at| at < stay) => Some(Change::NoteText {
                kind: SINCE,
                key: key.into(),
                value: now.to_string(),
            }),
            (false, Some(_)) => Some(Change::Clear {
                kind: SINCE,
                key: key.into(),
            }),
            _ => None,
        };
        Decision {
            changes: change.into_iter().collect(),
            actions: Vec::new(),
        }
    }

    pub fn decide_silent(
        takes: bool,
        items: &[TellItemSnap],
        unreached: Option<&Unreached>,
        now: i64,
    ) -> bool {
        takes
            && (unreached.is_some_and(|kept| uncounted::awake(kept.first, kept.last) >= WAIT)
                || items.iter().any(|item| {
                    item.told_at
                        .is_some_and(|at| uncounted::awake(at, now) >= WAIT)
                        && !item.answered
                }))
    }

    pub fn untolded(items: &[TellItemSnap]) -> Vec<String> {
        items
            .iter()
            .filter(|item| item.told_at.is_none())
            .map(|item| item.id.clone())
            .collect()
    }

    pub fn decide_remind(
        key: &str,
        waiting: bool,
        takes: bool,
        items: &[TellItemSnap],
        now: i64,
        words: &str,
    ) -> Option<(Decision<()>, Vec<String>, String)> {
        if waiting || takes {
            return None;
        }
        let due: Vec<(&str, i64)> = items
            .iter()
            .filter_map(|item| {
                let at = item.told_at?;
                (uncounted::awake(at, now) >= WAIT && !item.answered && !item.nudged)
                    .then_some((item.id.as_str(), at))
            })
            .collect();
        let earliest = due.iter().map(|&(_, at)| at).min()?;
        let ids: Vec<String> = due.iter().map(|&(id, _)| id.to_string()).collect();
        let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let text = Self::nudge_words(&id_refs, earliest, words);
        let changes = due
            .iter()
            .map(|&(id, at)| Change::NoteText {
                kind: NUDGED,
                key: format!("{key}/{id}"),
                value: format!("{at}:{now}"),
            })
            .collect();
        Some((
            Decision {
                changes,
                actions: Vec::new(),
            },
            ids,
            text,
        ))
    }

    pub fn marked_changes(
        existing: &HashMap<String, String>,
        open: &[String],
        current: &[(String, Option<String>)],
    ) -> Decision<()> {
        let mut changes = Vec::new();
        for (key, holder) in current {
            match holder {
                Some(name) if existing.get(key) != Some(name) => {
                    changes.push(Change::NoteText {
                        kind: autofix::HELD_BY,
                        key: key.clone(),
                        value: name.clone(),
                    });
                }
                None if existing.contains_key(key) => {
                    changes.push(Change::Clear {
                        kind: autofix::HELD_BY,
                        key: key.clone(),
                    });
                }
                _ => {}
            }
        }
        for key in existing.keys() {
            if !open.contains(key) {
                changes.push(Change::Clear {
                    kind: autofix::HELD_BY,
                    key: key.clone(),
                });
            }
        }
        Decision {
            changes,
            actions: Vec::new(),
        }
    }

    pub fn nudge_words(ids: &[&str], told: i64, suffix: &str) -> String {
        let ids: Vec<&str> = ids
            .iter()
            .map(|id| id.split('@').next().unwrap_or(id))
            .collect();
        let (items, verb) = match ids.as_slice() {
            [one] => (one.to_string(), "waits"),
            [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "wait"),
            [] => (String::new(), "wait"),
        };
        format!(
            "PR Watch: {items} {verb} for your answer since {} (UTC).{suffix}",
            &stamp(told)[11..16]
        )
    }

    pub fn decide_nudge(snap: &NudgeSnap, suffix: &str) -> Option<(Decision<()>, String)> {
        if snap.for_person || snap.stopped {
            return None;
        }
        let due: Vec<&NudgeItem> = snap
            .items
            .iter()
            .filter(|item| uncounted::awake(item.told_at, snap.now) >= snap.after)
            .collect();
        let earliest = due.iter().map(|item| item.told_at).min()?;
        let id_refs: Vec<&str> = due.iter().map(|item| item.id.as_str()).collect();
        let text =
            Self::nudge_words(&id_refs, earliest, suffix) + " At 20 minutes the card turns red.";
        let changes = due
            .iter()
            .map(|item| Change::NoteText {
                kind: NUDGED,
                key: format!("{}/{}", snap.key, item.id),
                value: format!("{}:{}", item.told_at, snap.now),
            })
            .collect();
        Some((
            Decision {
                changes,
                actions: Vec::new(),
            },
            text,
        ))
    }
}

#[cfg(test)]
#[path = "tests/holder.rs"]
mod tests;
