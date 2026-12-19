use prw_pr::picture::Thread;
use prw_store::decision::{Change, Decision};
use prw_types::failure::{refused, Failure};

use crate::items::GONE;
use crate::promise::Promise;

const DRAFT_SHOWN: usize = 300;

pub struct AckCandidate {
    pub id: String,
    pub mark: String,
    pub comment_ids: Vec<u64>,
    pub is_answerable_item: bool,
}

impl AckCandidate {
    pub fn matches(&self, id: &str) -> bool {
        let number = id.strip_prefix('c').unwrap_or(id);
        self.id == id
            || number
                .parse::<u64>()
                .is_ok_and(|n| n != 0 && self.comment_ids.contains(&n))
    }
}

pub struct AckSnap {
    pub key: String,
    pub requested: Vec<String>,
    pub candidates: Vec<AckCandidate>,
    pub now: i64,
}

pub struct ReplyCheckSnap {
    pub is_item: bool,
    pub local_path_error: Option<String>,
    pub reworded: bool,
}

pub struct ItemsRule;

impl ItemsRule {
    pub fn cut(text: &str) -> String {
        let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match one.char_indices().nth(DRAFT_SHOWN) {
            Some((end, _)) => format!("{}…", &one[..end]),
            None => one,
        }
    }

    pub fn decide_ack(snap: &AckSnap) -> Result<(Decision<()>, String), Failure> {
        let asked: Vec<String> = if snap.requested.is_empty() {
            snap.candidates
                .iter()
                .filter(|c| c.is_answerable_item)
                .map(|c| c.id.clone())
                .collect()
        } else {
            snap.requested.clone()
        };
        for id in &asked {
            if !snap.candidates.iter().any(|c| c.matches(id)) {
                return Err(refused(format!("{} has no open {id}", snap.key)));
            }
        }
        let now_s = snap.now.to_string();
        let changes = asked
            .iter()
            .filter_map(|id| {
                let candidate = snap.candidates.iter().find(|c| c.matches(id))?;
                Some(Change::NoteText {
                    kind: Thread::READ,
                    key: format!("{}/{}", snap.key, candidate.mark),
                    value: now_s.clone(),
                })
            })
            .collect();
        Ok((
            Decision {
                changes,
                actions: Vec::new(),
            },
            format!("{}: read {}\n", snap.key, asked.join(", ")),
        ))
    }

    pub fn validate_reply(snap: &ReplyCheckSnap, text: Option<&str>) -> Result<(), Failure> {
        if snap.is_item {
            return Err(refused(GONE));
        }
        if let Some(err) = &snap.local_path_error {
            return Err(refused(err.clone()));
        }
        Promise::kept_to(text, || Ok(snap.reworded))
    }
}

#[cfg(test)]
#[path = "tests/items.rs"]
mod tests;
