//! The read-first rule: a write reads its target as it is now, and writes nothing when what a person did by hand, or an
//! earlier write of ours, already did the job (DECISIONS "No outbox"). A read that does not answer does not stop the
//! write: the write meets the same trouble and says so, as `Unreached` or `Unsure`.
use serde_json::Value;

use super::{GithubPr, PrState, Why, Wrote};

impl GithubPr<'_> {
    /// The PR as GitHub says it now, in one read: its state and who was asked to review. None when GitHub does not
    /// answer.
    pub(super) fn requests_now(&self) -> Option<Value> {
        self.view("state,mergeCommit,reviewRequests").ok()
    }

    /// True when the PR is merged or closed.
    pub(super) fn ended(&self) -> bool {
        matches!(self.state(), PrState::Merged { .. } | PrState::Closed)
    }

    /// A comment in the PR's conversation unless the PR is merged or closed: a note nobody reads any more.
    pub fn comment_open(&self, body: &str) -> Wrote {
        if self.ended() {
            return Wrote::Already;
        }
        self.comment(body)
    }

    /// `comment_open`, and not twice: a comment of yours with these very words in the last 100 is `Already`. For a note
    /// that names what it is about (the heads of a rebase) or one sent again after an answer was lost.
    pub fn comment_once(&self, body: &str) -> Wrote {
        if self.ended() || self.said_already(body) {
            return Wrote::Already;
        }
        self.comment(body)
    }

    /// True when a comment of yours in the last 100 has these words.
    fn said_already(&self, body: &str) -> bool {
        let found = self.nodes().unwrap_or(Value::Null);
        found["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|one| {
                one["author"]["login"]
                    .as_str()
                    .is_some_and(|login| login.eq_ignore_ascii_case(&self.repo.me))
                    && one["body"]
                        .as_str()
                        .is_some_and(|text| text.trim() == body.trim())
            })
    }

    /// Your approval at `head`, unless GitHub shows one there already (`Already`). Refused when the PR is merged or
    /// closed, or its head is not `head`: an approval of code you did not read.
    pub fn approve(&self, head: &str) -> Wrote {
        if let Ok(facts) = self.facts() {
            if !facts.open {
                return refused("the PR is merged or closed");
            }
            if facts.head != head {
                return refused(&format!("the head moved to {}", facts.head));
            }
        }
        if self.approved_at(head) {
            return Wrote::Already;
        }
        self.review("APPROVE", head, "", &[])
    }

    /// True when the last review of yours that says anything is an approval at `head`.
    fn approved_at(&self, head: &str) -> bool {
        let Ok(reviews) = self.reviews() else {
            return false;
        };
        let mine = reviews.iter().rev().find(|one| {
            one["user"]["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(&self.repo.me))
                && one["state"] != "PENDING"
        });
        mine.is_some_and(|one| one["state"] == "APPROVED" && one["commit_id"] == head)
    }
}

fn refused(why: &str) -> Wrote {
    Wrote::Refused(Why(why.into()))
}

/// True when the PR as GitHub says it now needs no request: it merged or closed, or every one of `logins` is asked
/// already. A draft is the owner's to skip: it reads the draft from its picture.
pub(super) fn needless(now: &Value, logins: &[&str]) -> bool {
    let asked: Vec<&str> = now["reviewRequests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["login"].as_str())
        .collect();
    let all_asked = logins
        .iter()
        .all(|login| asked.iter().any(|one| one.eq_ignore_ascii_case(login)));
    matches!(
        PrState::parse(now),
        PrState::Merged { .. } | PrState::Closed
    ) || all_asked
}
