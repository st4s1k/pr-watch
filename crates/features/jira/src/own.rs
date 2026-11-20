//! The comments PR Watch's sessions wrote: a recorded id (`jira-own`, one row per `<KEY> <id>`), or the story's status
//! comment of your account. Every reader of a ticket's comments leaves them out through this one rule.
use std::collections::HashSet;

use prw_core::keep;
use prw_core::store::Connection;
use serde_json::Value;

use crate::OWN;

/// Which comments are PR Watch's own: those of your account that open with "Status", and the recorded ids.
pub struct OwnComments {
    me: String,
    ids: HashSet<String>,
}

impl OwnComments {
    /// The ids PR Watch's sessions recorded as their own comments, and your account `me`.
    pub fn of(conn: &Connection, me: &str) -> Self {
        let ids = keep::Keep::on(conn)
            .notes(OWN)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(key, _)| key.split(' ').next_back().map(String::from))
            .collect();
        Self {
            me: me.to_string(),
            ids,
        }
    }

    /// The opening of a comment says "Status" (Jira's rich text, or a plain text's first line).
    fn is_status(body: &Value) -> bool {
        if let Some(text) = body.as_str() {
            return text.trim().to_lowercase().starts_with("status");
        }
        let first = &body["content"][0];
        let words: String = first["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["text"].as_str())
            .collect();
        first["type"] == "heading" && words.trim().eq_ignore_ascii_case("status")
    }

    /// A comment PR Watch's sessions wrote: a recorded id, or the story's status comment of your account.
    pub fn is_own(&self, comment: &Value) -> bool {
        let mine = !self.me.is_empty()
            && comment["author"]["accountId"].as_str() == Some(self.me.as_str())
            && Self::is_status(&comment["body"]);
        mine || comment["id"]
            .as_str()
            .is_some_and(|id| self.ids.contains(id))
    }
}

#[cfg(test)]
#[path = "tests/own.rs"]
mod tests;
