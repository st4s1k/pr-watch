//! A merged subtask's lines of its story's status comment: PR Watch's own code takes the lines that name the subtask
//! off the Waiting on and Not changed sections, in one edit (`MergedSubtask::take_lines`). The session cannot: `prw jira
//! line` is the session's, and nobody else owns these lines after the merge.
use prw_core::jira::Jira;
use prw_core::store::Connection;
use prw_core::wire::Failure;

use crate::line::Section;
use crate::status::Writer;
use crate::{failure, Issue};

/// The sections a merged subtask leaves.
const SECTIONS: [&str; 2] = ["Waiting on", "Not changed"];

/// One merged subtask, to be taken off the status comments of its story.
pub struct MergedSubtask<'a> {
    pub jira: &'a Jira,
    pub conn: &'a Connection,
}

/// Whether `text` names `key` as a whole word: `PRJ-12` is not in `PRJ-120` or `XPRJ-12`.
fn names(text: &str, key: &str) -> bool {
    text.match_indices(key).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + key.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '-')
            && !after.is_some_and(char::is_alphanumeric)
    })
}

impl MergedSubtask<'_> {
    /// Takes the lines that name `key` off `story`'s Waiting on and Not changed, in one edit. A line that also names one
    /// of `open` (the story's other subtasks that have not merged) stays. True when it sent an edit; false when the
    /// story has no status comment or no line is to go.
    pub fn take_lines(&self, story: &str, key: &str, open: &[&str]) -> Result<bool, Failure> {
        let found = Issue::of(self.jira, story)
            .status_comment()
            .map_err(failure)?;
        let Some(comment) = found else {
            return Ok(false);
        };
        let mut nodes = comment["body"]["content"]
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
            let places = section.places(&nodes, bounds.clone(), named);
            if !places.is_empty() {
                nodes = Section::without(nodes, &places, bounds);
            }
        }
        if nodes == before {
            return Ok(false);
        }
        let body = serde_json::json!({"type": "doc", "version": 1, "content": nodes});
        let id = comment["id"].as_str().unwrap_or_default();
        Writer {
            jira: self.jira,
            conn: self.conn,
        }
        .put(story, id, &body)?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/merged.rs"]
mod tests;
