use prw_core::jirarest::JiraRest;
use prw_core::store::Connection;
use prw_core::wire::Failure;

use crate::line::Section;
use crate::status::Writer;
use crate::{failure, JiraTracker, Tracker};

const SECTIONS: [&str; 2] = ["Waiting on", "Not changed"];

pub struct MergedSubtask<'a> {
    pub jira: &'a dyn JiraRest,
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
        let tracker = JiraTracker::of(self.jira);
        let found = tracker.status_comment(story).map_err(failure)?;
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
            let places = Section::places(&nodes, bounds.clone(), named);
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
            tracker: &tracker,
            conn: self.conn,
        }
        .put(story, id, &body)?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/merged.rs"]
mod tests;
