use std::collections::HashSet;

use prw_core::jira::ticket::Comment;
use prw_core::keep;
use prw_core::store::Connection;
use serde_json::Value;

use crate::OWN;

pub struct OwnComments {
    me: String,
    ids: HashSet<String>,
}

impl OwnComments {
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

    pub fn is_own(&self, comment: &Comment) -> bool {
        let mine = !self.me.is_empty()
            && comment.author.account_id == self.me
            && Self::is_status(&comment.body);
        mine || self.ids.contains(&comment.id)
    }
}

#[cfg(test)]
#[path = "tests/own.rs"]
mod tests;
