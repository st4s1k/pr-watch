use prw_core::ticketboard::TicketBoard;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use prw_types::TicketKey;

use crate::failure;
use crate::issue::Issue;
use crate::line::Section;
use crate::status::Writer;

const SECTIONS: [&str; 2] = ["Waiting on", "Not changed"];

pub struct MergedSubtask<'a> {
    pub board: &'a dyn TicketBoard,
    pub conn: &'a Connection,
}

fn names(text: &str, key: &str) -> bool {
    text.match_indices(key).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + key.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '-')
            && !after.is_some_and(char::is_alphanumeric)
    })
}

impl MergedSubtask<'_> {
    pub fn take_lines(&self, story: &str, key: &str, open: &[&str]) -> Result<bool, Failure> {
        let story_key: TicketKey = story.parse()?;
        let found = Issue::status_comment_on(self.board, &story_key).map_err(failure)?;
        let Some(comment) = found else {
            return Ok(false);
        };
        let mut nodes = comment.body["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let before = nodes.clone();
        for name in SECTIONS {
            let section = Section { name };
            let Some(bounds) = section.bounds(&nodes) else {
                continue;
            };
            let named = |node: &serde_json::Value| {
                let text = prw_core::jira::adf::plain(node);
                names(&text, key) && !open.iter().any(|other| names(&text, other))
            };
            let places = Section::places(&nodes, bounds.clone(), named);
            if !places.is_empty() {
                nodes = Section::without(nodes, &places, bounds);
            }
        }
        if nodes == before {
            return Ok(false);
        }
        let body = serde_json::json!({"type": "doc", "version": 1, "content": nodes});
        Writer {
            board: self.board,
            conn: self.conn,
        }
        .put(&story_key, &comment.id, &body)?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/merged.rs"]
mod tests;
