use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::GithubError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Facts {
    #[serde(rename = "state", deserialize_with = "Facts::open")]
    pub open: bool,
    pub head: CommitSha,
    pub author: GitLogin,
    pub base: String,
    pub default_branch: String,
}

impl Facts {
    pub(super) const JQ: &str =
        "{state,head:.head.sha,author:.user.login,base:.base.ref,default_branch:.base.repo.default_branch}";

    pub(super) fn read(out: &str) -> Result<Facts, Error> {
        serde_json::from_str(out).map_err(|why| Error::Garbled {
            what: "GitHub's PR facts".into(),
            why,
        })
    }

    fn open<'de, D: Deserializer<'de>>(state: D) -> Result<bool, D::Error> {
        Ok(match RestState::deserialize(state)? {
            RestState::Open => true,
            RestState::Closed => false,
        })
    }

    pub fn to_default(&self) -> bool {
        self.default_branch.is_empty() || self.base == self.default_branch
    }
}

pub struct Inline {
    pub path: String,
    pub line: u64,
    pub body: String,
}

pub struct MergedReview {
    pub author: Option<GitLogin>,
    pub reviewers: Vec<GitLogin>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    Comment,
}

impl ReviewEvent {
    pub const fn word(self) -> &'static str {
        match self {
            ReviewEvent::Approve => "APPROVE",
            ReviewEvent::RequestChanges => "REQUEST_CHANGES",
            ReviewEvent::Comment => "COMMENT",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    Dismissed,
    Gone,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum RestState {
    Open,
    Closed,
}

#[derive(PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum ReviewState {
    Approved,
    ChangesRequested,
    Commented,
    Pending,
    Dismissed,
}

impl Standing {
    pub(super) fn read(out: &str) -> Result<Standing, Error> {
        let state =
            ReviewState::deserialize(Value::from(out.trim())).map_err(|why| Error::Garbled {
                what: "GitHub's review state".into(),
                why,
            })?;
        Ok(match state {
            ReviewState::Dismissed => Standing::Dismissed,
            ReviewState::Approved
            | ReviewState::ChangesRequested
            | ReviewState::Commented
            | ReviewState::Pending => Standing::Active,
        })
    }
}

#[derive(Deserialize)]
pub(super) struct Login {
    pub(super) login: GitLogin,
}

#[derive(Deserialize)]
pub(super) struct Review {
    #[serde(deserialize_with = "Option::deserialize")]
    user: Option<Login>,
    state: ReviewState,
    #[serde(deserialize_with = "Option::deserialize")]
    commit_id: Option<CommitSha>,
}

impl Review {
    pub(super) fn read(out: &str) -> Result<Vec<Review>, Error> {
        serde_json::from_str(out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })
    }

    pub(super) fn approved_at(reviews: &[Review], me: &GitLogin, head: &CommitSha) -> bool {
        let mine = reviews.iter().rev().find(|one| {
            one.user
                .as_ref()
                .is_some_and(|user| user.login.eq_ignore_ascii_case(me))
                && one.state != ReviewState::Pending
        });
        mine.is_some_and(|one| {
            one.state == ReviewState::Approved && one.commit_id.as_ref() == Some(head)
        })
    }
}

pub(super) const ALREADY: &str = "dismissed pull request review";

pub(super) const MERGED: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 50) { nodes { ... on PullRequest { \
    author { login } reviews(last: 30) { nodes { author { __typename login } } } } } } }";

pub(super) const NODES: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } } comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }";

#[cfg(test)]
#[path = "tests/reviews.rs"]
mod tests;
