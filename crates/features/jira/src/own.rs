use std::collections::HashSet;

use prw_core::jira::ticket::Comment;
use prw_store::keep;
use prw_store::store::Db;
use serde_json::Value;

use crate::issue::Issue;
use crate::OWN;

pub struct OwnComments {
    me: Option<prw_types::AccountId>,
    ids: HashSet<String>,
}

impl OwnComments {
    pub fn of(conn: &Db, me: &str) -> Self {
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

    pub(crate) fn is_status(body: &Value) -> bool {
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

    pub fn status<'c>(&self, comments: &'c [Comment]) -> Option<&'c Comment> {
        comments
            .iter()
            .find(|one| Issue::status_text_of(one).is_some() && self.is_own(one))
    }

    pub fn nobodys(&self, comments: &[Comment]) -> bool {
        !comments.iter().any(|one| {
            Self::is_status(&one.body)
                || (Issue::status_text_of(one).is_some() && !self.is_others(one))
        })
    }

    fn is_others(&self, comment: &Comment) -> bool {
        comment.author.account_id.is_some() && comment.author.account_id != self.me
    }

    pub fn is_own(&self, comment: &Comment) -> bool {
        let mine = self
            .me
            .as_ref()
            .is_some_and(|me| comment.author.account_id.as_ref() == Some(me))
            && Self::is_status(&comment.body);
        mine || (self.ids.contains(&comment.id) && !self.is_others(comment))
    }
}

#[cfg(test)]
#[path = "tests/own.rs"]
mod tests;
