//! What others did on a PR that your review of its head may not have read: their words with the time they came, and the
//! threads of yours they resolved. `Picture::news` weighs them against the last pass (`Mark`).
use std::collections::BTreeMap;

use serde_json::Value;

use crate::conversation::{login, mine, nodes, teammate, text};
use crate::picture::{Resolved, Said};

/// A review with no words that approves or was dismissed asks nothing, so it is no news (it may still carry comments on
/// lines: each is a thread, read below).
fn wordless(review: &Value) -> bool {
    matches!(text(review, "state"), "APPROVED" | "DISMISSED")
        && text(review, "body").trim().is_empty()
}

/// Each other person's latest word: a comment of the conversation, a review with words, the last comment of a thread
/// (a reply under yours, or a line comment of their own). Yours, a bot's, a hidden one and PR Watch's own are left out.
pub fn said(pull: &Value, me: &str) -> Vec<Said> {
    let mut latest = BTreeMap::<String, String>::new();
    let mut note = |by: &str, at: &str| {
        let kept = latest.entry(by.to_string()).or_default();
        if at > kept.as_str() {
            *kept = at.to_string();
        }
    };
    for comment in nodes(pull, "comments") {
        if comment["isMinimized"] != true && teammate(comment, me) {
            note(login(comment), text(comment, "createdAt"));
        }
    }
    for review in nodes(pull, "reviews") {
        if text(review, "state") != "PENDING" && teammate(review, me) && !wordless(review) {
            let at = [text(review, "submittedAt"), text(review, "createdAt")]
                .into_iter()
                .find(|at| !at.is_empty());
            note(login(review), at.unwrap_or(""));
        }
    }
    for thread in nodes(pull, "reviewThreads") {
        let last = thread["last"]["nodes"]
            .as_array()
            .and_then(|nodes| nodes.last())
            .unwrap_or(&Value::Null);
        if !login(last).is_empty() && teammate(last, me) {
            note(login(last), text(last, "createdAt"));
        }
    }
    latest.into_iter().map(|(by, at)| Said { by, at }).collect()
}

/// The threads of yours that someone other than you resolved.
pub fn resolved(pull: &Value, me: &str) -> Vec<Resolved> {
    nodes(pull, "reviewThreads")
        .iter()
        .filter(|thread| thread["isResolved"] == true)
        .filter(|thread| mine(&thread["comments"]["nodes"][0], me))
        .map(|thread| Resolved {
            id: text(thread, "id").into(),
            by: thread["resolvedBy"]["login"]
                .as_str()
                .filter(|by| !by.is_empty())
                .unwrap_or("someone")
                .into(),
            text: text(&thread["comments"]["nodes"][0], "body").into(),
        })
        .filter(|one| !one.by.eq_ignore_ascii_case(me))
        .collect()
}

#[cfg(test)]
#[path = "tests/news.rs"]
mod tests;
