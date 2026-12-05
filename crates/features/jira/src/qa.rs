use prw_core::jira::adf;
use prw_core::store::{self, Connection};
use prw_core::wire::{usage, Reply};
use serde_json::Value;

use crate::byhand::ByHand;
use crate::mention::Mentions;
use crate::status::Status;
use crate::wiki::Wiki;
use crate::{JiraTracker, Tracker, Word};

pub(crate) const HEADING: &str = "For QA";

pub const NOT_YET: &str = "No: not yet";

pub(crate) struct Qa<'a> {
    tracker: &'a dyn Tracker,
    conn: &'a Connection,
    key: &'a str,
    dry_run: bool,
}

impl Qa<'_> {
    pub(crate) fn first(body: &mut Value) {
        let has = body["content"].as_array().is_some_and(|nodes| {
            nodes.iter().any(|node| {
                Self::is_heading(node) && adf::plain(node).trim().eq_ignore_ascii_case(HEADING)
            })
        });
        if has {
            let note = adf::to_adf(NOT_YET)["content"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            body["content"] = Value::Array(Self::with_note(body, note));
        }
    }

    fn is_heading(node: &Value) -> bool {
        node["type"] == "heading"
    }

    pub(crate) fn with_note(doc: &Value, note: Vec<Value>) -> Vec<Value> {
        let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let at = nodes.iter().position(|node| {
            Self::is_heading(node) && adf::plain(node).trim().eq_ignore_ascii_case(HEADING)
        });
        let Some(at) = at else {
            nodes.extend(
                adf::to_adf(&format!("#### {HEADING}"))["content"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            );
            nodes.extend(note);
            return nodes;
        };
        let end = nodes[at + 1..]
            .iter()
            .position(Self::is_heading)
            .map_or(nodes.len(), |next| at + 1 + next);
        let kept: Vec<Value> = nodes[at + 1..end]
            .iter()
            .filter(|node| ByHand::is_line(node))
            .cloned()
            .collect();
        nodes.splice(at + 1..end, note.into_iter().chain(kept));
        nodes
    }

    pub(crate) fn run(word: &Word, key: &str, file: &str) -> Reply {
        let text = Wiki::read(file)?;
        let jira = word.open()?;
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        Qa {
            tracker: &JiraTracker::of(&jira),
            conn: &conn,
            key,
            dry_run: word.args().has("--dry-run"),
        }
        .write(adf::to_adf(&text))
    }

    fn write(&self, mut note: Value) -> Reply {
        Mentions::of(self.tracker).fill(&mut note)?;
        let note = note["content"].as_array().cloned().unwrap_or_default();
        Status {
            tracker: self.tracker,
            conn: self.conn,
            dry_run: self.dry_run,
        }
        .edit(self.key, |doc| Ok(Self::with_note(doc, note)))
    }
}

#[cfg(test)]
#[path = "tests/qa.rs"]
mod tests;
