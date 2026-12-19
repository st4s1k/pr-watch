use prw_core::githost::MergedReview;
use prw_pr::engine::ASKED;
use prw_pr::picture::{Picture, Review};
use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision};
use prw_types::{clock, GitLogin};

use crate::ask::{AGAIN, DAYS, GIVEN, GROUP_ASKED};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingReview {
    pub requested: bool,
    pub by_person: bool,
}

pub struct AskFirstSnap {
    pub key: String,
    pub already_asked: bool,
    pub has_session: bool,
    pub group_started: bool,
    pub existing: ExistingReview,
    pub group: Option<(String, Vec<String>)>,
    pub now: i64,
}

#[derive(Debug, PartialEq)]
pub enum FirstOutcome {
    Nothing,
    MarkSeen(Decision<()>),
    Group { group: String, logins: Vec<String> },
    Rotate { since: String },
}

#[derive(Debug, PartialEq, Eq)]
pub struct PendingAsk {
    pub asked: Vec<String>,
    pub due: Vec<String>,
}

pub struct AskRule;

impl AskRule {
    pub fn person(login: &str, me: Option<&GitLogin>) -> bool {
        !login.is_empty()
            && !login.ends_with("[bot]")
            && me.is_none_or(|me| !login.eq_ignore_ascii_case(me.as_str()))
    }

    pub fn in_turn(logins: Vec<String>, last: &str) -> Vec<String> {
        let at = logins
            .iter()
            .position(|login| login.to_lowercase() > last.to_lowercase())
            .unwrap_or(0);
        let mut order = logins;
        order.rotate_left(at);
        order
    }

    pub fn since_date(now: i64) -> String {
        clock::stamp(now - DAYS * clock::DAY)[..10].to_string()
    }

    pub fn reviewers_from(merged: &[MergedReview], me: Option<&GitLogin>) -> Vec<String> {
        let mut logins: Vec<String> = merged
            .iter()
            .flat_map(|pr| {
                let author = pr.author.as_ref();
                pr.reviewers
                    .iter()
                    .filter(move |login| {
                        Self::person(login.as_str(), me) && Self::person(login.as_str(), author)
                    })
                    .map(ToString::to_string)
            })
            .collect();
        logins.sort_by_key(|login| login.to_lowercase());
        logins.dedup();
        logins
    }

    pub fn has_person_review(picture: &Picture, me: Option<&GitLogin>) -> bool {
        picture
            .reviews
            .iter()
            .any(|review| Self::person(&review.by, me) && !review.mine)
    }

    pub fn decide_first(read: &ReadAt<AskFirstSnap>) -> FirstOutcome {
        let snap = &read.value;
        if snap.already_asked || !snap.has_session {
            return FirstOutcome::Nothing;
        }
        if !snap.group_started && (snap.existing.requested || snap.existing.by_person) {
            return FirstOutcome::MarkSeen(Decision {
                changes: vec![Change::NoteText {
                    kind: ASKED,
                    key: snap.key.clone(),
                    value: "seen".into(),
                }],
                actions: Vec::new(),
            });
        }
        if let Some((group, logins)) = &snap.group {
            return FirstOutcome::Group {
                group: group.clone(),
                logins: logins.clone(),
            };
        }
        FirstOutcome::Rotate {
            since: Self::since_date(snap.now),
        }
    }

    pub fn group_pending(
        kept: Option<&str>,
        logins: Vec<String>,
        me: Option<&GitLogin>,
    ) -> PendingAsk {
        let asked: Vec<String> = kept
            .unwrap_or_default()
            .split(',')
            .filter(|login| !login.is_empty())
            .map(String::from)
            .collect();
        let due: Vec<String> = logins
            .into_iter()
            .filter(|login| Self::person(login, me))
            .filter(|login| !asked.iter().any(|done| done.eq_ignore_ascii_case(login)))
            .collect();
        PendingAsk { asked, due }
    }

    pub fn decide_group_finish(key: &str, group: &str) -> Decision<()> {
        Decision {
            changes: vec![
                Change::NoteText {
                    kind: ASKED,
                    key: key.into(),
                    value: group.into(),
                },
                Change::Clear {
                    kind: GROUP_ASKED,
                    key: key.into(),
                },
            ],
            actions: Vec::new(),
        }
    }

    pub fn last_reviews<'a>(reviews: &'a [Review], me: Option<&GitLogin>) -> Vec<&'a Review> {
        let mut last: Vec<&Review> = Vec::new();
        for review in reviews.iter().filter(|review| {
            GIVEN.contains(&review.state.as_str()) && Self::person(&review.by, me) && !review.mine
        }) {
            last.retain(|one| one.by != review.by);
            last.push(review);
        }
        last
    }

    pub fn lost(read: &ReadAt<&Picture>, me: Option<&GitLogin>, same: &str) -> Vec<String> {
        let picture = read.value;
        let waiting: Vec<String> = picture
            .threads
            .iter()
            .filter(|thread| same.is_empty() && !thread.answered)
            .map(|thread| thread.by.to_lowercase())
            .collect();
        Self::last_reviews(&picture.reviews, me)
            .into_iter()
            .filter(|review| review.head.is_some() && review.head.as_ref() != Some(&read.head))
            .filter(|review| {
                review.state == "DISMISSED"
                    || !same.split(' ').any(|head| {
                        review.head.as_ref().map(prw_types::CommitSha::as_str) == Some(head)
                    })
            })
            .filter(|review| !waiting.contains(&review.by.to_lowercase()))
            .map(|review| review.by.clone())
            .collect()
    }

    pub fn decide_again(
        read: &ReadAt<&Picture>,
        me: Option<&GitLogin>,
        kept_again: Option<&str>,
        same: &str,
    ) -> PendingAsk {
        let (head, done) = kept_again
            .unwrap_or_default()
            .split_once('|')
            .unwrap_or(("", ""));
        let asked: Vec<String> = if head == read.head_str() {
            done.split(',')
                .filter(|login| !login.is_empty())
                .map(String::from)
                .collect()
        } else {
            Vec::new()
        };
        let due = Self::lost(read, me, same)
            .into_iter()
            .filter(|login| !asked.contains(login))
            .collect();
        PendingAsk { asked, due }
    }

    pub fn again_note(key: &str, head: &str, asked: &[String]) -> Change {
        Change::NoteText {
            kind: AGAIN,
            key: key.into(),
            value: format!("{head}|{}", asked.join(",")),
        }
    }
}

#[cfg(test)]
#[path = "tests/ask.rs"]
mod tests;
