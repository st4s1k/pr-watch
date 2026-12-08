use serde::Deserialize;
use serde_json::Value;

use prw_core::githost::{Facts, Standing};
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::gitlogin::GitLogin;

#[derive(PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum ReviewState {
    Approved,
    ChangesRequested,
    Commented,
    Pending,
    Dismissed,
}

#[derive(Deserialize)]
pub(super) struct Login {
    pub(super) login: GitLogin,
}

#[derive(Deserialize)]
pub(super) struct ReviewAnswer {
    #[serde(deserialize_with = "Option::deserialize")]
    user: Option<Login>,
    state: ReviewState,
    #[serde(deserialize_with = "Option::deserialize")]
    commit_id: Option<CommitSha>,
}

impl ReviewAnswer {
    pub(super) const JQ: &str =
        "{state,head:.head.sha,author:.user.login,base:.base.ref,default_branch:.base.repo.default_branch}";

    pub(super) fn read(out: &str) -> Result<Vec<ReviewAnswer>, Error> {
        serde_json::from_str(out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })
    }

    pub(super) fn approved_at(reviews: &[ReviewAnswer], me: &GitLogin, head: &CommitSha) -> bool {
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

    pub(super) fn facts(out: &str) -> Result<Facts, Error> {
        serde_json::from_str(out).map_err(|why| Error::Garbled {
            what: "GitHub's PR facts".into(),
            why,
        })
    }

    pub(super) fn standing(out: &str) -> Result<Standing, Error> {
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

pub(super) const ALREADY: &str = "dismissed pull request review";

pub(super) const MERGED: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 50) { nodes { ... on PullRequest { \
    author { login } reviews(last: 30) { nodes { author { __typename login } } } } } } }";

pub(super) const NODES: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } } comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }";

#[cfg(test)]
#[path = "tests/reviews.rs"]
mod tests;
