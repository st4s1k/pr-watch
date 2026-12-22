use prw_core::githost::MergedReview;
use prw_pr::engine::ASKED;
use prw_pr::picture::{Picture, Review};
use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision};
use prw_types::{clock, GitLogin};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ask::{AGAIN, DAYS, GIVEN, GROUP_ASKED, GROUP_START};

#[derive(Debug, Default)]
pub struct OnGitHub {
    pub requested: Vec<String>,
    pub reviewed: Vec<String>,
    pub taken_off: Vec<String>,
}

impl OnGitHub {
    pub fn of(picture: &Picture, me: Option<&GitLogin>) -> OnGitHub {
        let reviewed = picture
            .reviews
            .iter()
            .filter(|review| AskRule::person(&review.by, me) && !review.mine);
        let taken_off = picture.asks.iter().filter(|event| event.removed);
        OnGitHub {
            requested: picture.requested.clone(),
            reviewed: reviewed.map(|review| review.by.clone()).collect(),
            taken_off: taken_off.map(|event| event.login.clone()).collect(),
        }
    }

    fn people(&self) -> impl Iterator<Item = &String> {
        self.requested.iter().chain(&self.reviewed)
    }

    pub fn was_asked(&self, login: &str) -> bool {
        self.people()
            .chain(&self.taken_off)
            .any(|one| one.eq_ignore_ascii_case(login))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewerGroup {
    pub name: String,
    pub logins: Vec<String>,
}

impl ReviewerGroup {
    fn has(&self, login: &str) -> bool {
        self.logins
            .iter()
            .any(|one| one.eq_ignore_ascii_case(login))
    }
}

pub struct GroupStarted {
    pub group: Option<ReviewerGroup>,
    pub asked: Vec<String>,
}

pub struct AskFirstSnap {
    pub already_asked: bool,
    pub has_session: bool,
    pub started: Option<GroupStarted>,
    pub on_github: OnGitHub,
    pub group: Option<ReviewerGroup>,
    pub now: i64,
}

#[derive(Debug, PartialEq)]
pub enum FirstOutcome {
    Nothing,
    MarkSeen,
    Group {
        group: ReviewerGroup,
        pending: PendingAsk,
    },
    Rotate {
        since: String,
    },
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

    pub fn decide_first(read: &ReadAt<AskFirstSnap>, me: Option<&GitLogin>) -> FirstOutcome {
        let snap = &read.value;
        if snap.already_asked || !snap.has_session {
            return FirstOutcome::Nothing;
        }
        let asked = snap
            .started
            .as_ref()
            .map_or_else(Vec::new, |started| started.asked.clone());
        let somebody = !asked.is_empty() || snap.on_github.people().next().is_some();
        let group = if somebody {
            Self::group_to_finish(snap)
        } else {
            snap.group.clone()
        };
        match group {
            Some(group) => FirstOutcome::Group {
                pending: Self::group_pending(asked, &snap.on_github, &group.logins, me),
                group,
            },
            None if somebody => FirstOutcome::MarkSeen,
            None => FirstOutcome::Rotate {
                since: Self::since_date(snap.now),
            },
        }
    }

    fn group_to_finish(snap: &AskFirstSnap) -> Option<ReviewerGroup> {
        let started = snap.started.as_ref()?;
        let now = snap.group.as_ref()?;
        let start = started.group.as_ref().unwrap_or(now);
        let reached =
            !started.asked.is_empty() || snap.on_github.people().any(|login| start.has(login));
        (start.name == now.name && reached).then(|| ReviewerGroup {
            name: now.name.clone(),
            logins: now
                .logins
                .iter()
                .filter(|login| start.has(login))
                .cloned()
                .collect(),
        })
    }

    pub fn group_pending(
        mut asked: Vec<String>,
        on_github: &OnGitHub,
        logins: &[String],
        me: Option<&GitLogin>,
    ) -> PendingAsk {
        let (known, due): (Vec<String>, Vec<String>) = logins
            .iter()
            .filter(|login| Self::person(login, me))
            .filter(|login| !asked.iter().any(|done| done.eq_ignore_ascii_case(login)))
            .cloned()
            .partition(|login| on_github.was_asked(login));
        asked.extend(known);
        PendingAsk { asked, due }
    }

    pub fn group_start(key: &str, group: &ReviewerGroup, asked: &[String]) -> [Change; 2] {
        [
            Change::NoteText {
                kind: GROUP_ASKED,
                key: key.into(),
                value: asked.join(","),
            },
            Change::Note {
                kind: GROUP_START,
                key: key.into(),
                value: json!(group),
            },
        ]
    }

    pub fn decide_finish(key: &str, who: &str) -> Decision<()> {
        Decision {
            changes: vec![
                Change::NoteText {
                    kind: ASKED,
                    key: key.into(),
                    value: who.into(),
                },
                Change::Clear {
                    kind: GROUP_ASKED,
                    key: key.into(),
                },
                Change::Clear {
                    kind: GROUP_START,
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
