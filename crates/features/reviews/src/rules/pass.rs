use prw_pr::engine::{PASS_ENDED, PASS_MARK, PASS_SESSION, PASS_SHORT};
use prw_pr::picture::Mark;
use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision};
use prw_types::{clock, CommitSha};

pub const BY_HAND: &str = "pass-asked";
const FIRST: &str = "1";
const WHOLE: &str = "whole";
pub const READ_NOTE: &str = "pass-head";
pub const RESUME_NOTE: &str = "pass-resume";
pub const NEWS_NOTE: &str = "pass-news";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ByHand {
    #[default]
    No,
    First,
    Whole,
}

impl ByHand {
    pub fn of_note(note: Option<&str>) -> Self {
        match note {
            None => Self::No,
            Some(WHOLE) => Self::Whole,
            Some(_) => Self::First,
        }
    }

    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::No => None,
            Self::First => Some(FIRST),
            Self::Whole => Some(WHOLE),
        }
    }
}

pub struct PassStartSnap {
    pub session_id: String,
    pub resolved_ids: Vec<String>,
    pub by_hand: ByHand,
    pub known_at: i64,
}

pub struct PassRule;

impl PassRule {
    fn started_changes(head: Option<CommitSha>, snap: &PassStartSnap, key: &str) -> Decision<()> {
        let head_str = head.as_ref().map_or("", CommitSha::as_str).to_string();
        let mark = Mark {
            head,
            at: clock::stamp(snap.known_at),
            resolved: snap.resolved_ids.clone(),
            others: true,
            read: Vec::new(),
        };
        let by_hand_change = match snap.by_hand.note() {
            Some(note) => Change::NoteText {
                kind: BY_HAND,
                key: key.into(),
                value: note.into(),
            },
            None => Change::Clear {
                kind: BY_HAND,
                key: key.into(),
            },
        };
        Decision {
            changes: vec![
                Change::NoteText {
                    kind: PASS_SESSION,
                    key: key.into(),
                    value: snap.session_id.clone(),
                },
                Change::NoteText {
                    kind: READ_NOTE,
                    key: key.into(),
                    value: head_str,
                },
                Change::NoteText {
                    kind: PASS_MARK,
                    key: key.into(),
                    value: serde_json::to_string(&mark).unwrap_or_default(),
                },
                Change::Clear {
                    kind: RESUME_NOTE,
                    key: key.into(),
                },
                by_hand_change,
            ],
            actions: Vec::new(),
        }
    }

    pub fn decide_started(read: &ReadAt<PassStartSnap>, key: &str) -> Decision<()> {
        Self::started_changes(Some(read.head.clone()), &read.value, key)
    }

    pub fn decide_started_without_head(snap: &PassStartSnap, key: &str) -> Decision<()> {
        Self::started_changes(None, snap, key)
    }

    pub fn decide_finish_cleanup(key: &str, has_short: bool, head: Option<&str>) -> Decision<bool> {
        if has_short {
            return Decision {
                changes: vec![Change::Clear {
                    kind: PASS_SHORT,
                    key: key.into(),
                }],
                actions: vec![true],
            };
        }
        let mut changes = vec![
            Change::Clear {
                kind: NEWS_NOTE,
                key: key.into(),
            },
            Change::Clear {
                kind: RESUME_NOTE,
                key: key.into(),
            },
        ];
        if let Some(head) = head {
            changes.push(Change::NoteText {
                kind: PASS_ENDED,
                key: key.into(),
                value: head.into(),
            });
        }
        Decision {
            changes,
            actions: vec![false],
        }
    }

    pub fn review_over_word(
        pr_in_review: bool,
        kept_job: &str,
        mine: bool,
        posted_count: usize,
    ) -> Option<&'static str> {
        if !pr_in_review || !kept_job.starts_with("review-") || mine {
            return None;
        }
        Some(if posted_count > 0 {
            "findings"
        } else {
            "nothing"
        })
    }
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
