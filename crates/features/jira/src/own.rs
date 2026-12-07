use std::collections::HashSet;

use prw_core::jira::ticket::Comment;
use prw_store::keep;
use prw_store::store::Connection;
use serde_json::Value;

use crate::OWN;

pub struct OwnComments {
    me: Option<prw_types::AccountId>,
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
            me: me.parse().ok(),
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
        let mine = self
            .me
            .as_ref()
            .is_some_and(|me| comment.author.account_id.as_ref() == Some(me))
            && Self::is_status(&comment.body);
        mine || self.ids.contains(&comment.id)
    }
}

#[cfg(test)]
#[path = "tests/own.rs"]
mod tests;
