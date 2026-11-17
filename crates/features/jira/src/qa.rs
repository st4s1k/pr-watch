//! `prw jira qa <KEY> <file> [--dry-run]`: the QA note. The file holds what a tester does ("No: <why>" while nothing can
//! be tested, else numbered steps); PR Watch puts it under the For QA heading of the story's one status comment, in
//! place (it replaces the story's whole For QA part), and leaves every other part as it is. Only the session of the
//! story's last merge writes it: the gate is `prw_tickets::qa_waits`, before this runs. The story is the ticket's own story (a real subtask's parent), else the ticket itself; never an epic. A story with
//! no status comment gets nothing (the session's first PR posts it).
use std::fs;

use prw_core::jira::adf;
use prw_core::wire::{usage, Reply};
use serde_json::Value;

use crate::mention::Mentions;
use crate::status::Status;
use crate::Word;

pub(crate) const HEADING: &str = "For QA";

/// The line a status comment's first post leaves under For QA: nothing is written for QA yet. PR Watch reads it as an
/// empty note, never as "QA cannot test it". The skill `prw-pr-implement` names the same words.
pub const NOT_YET: &str = "No: not yet";

/// The QA note of one story, put under the For QA heading of its status comment.
pub(crate) struct Qa<'a> {
    pub key: &'a str,
    pub file: &'a str,
}

impl Qa<'_> {
    /// `body`'s For QA part made `NOT_YET`, whatever a session wrote there; a comment with no For QA heading is left as
    /// it is.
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

    /// `doc`'s nodes with what follows its For QA heading (up to the next heading) replaced by `note`; the heading is
    /// added at the end when the comment has none.
    fn with_note(doc: &Value, note: Vec<Value>) -> Vec<Value> {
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
        nodes.splice(at + 1..end, note);
        nodes
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let (key, file) = (self.key, self.file);
        let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let mut note = adf::to_adf(&text);
        let jira = word.open()?;
        Mentions::of(&jira).fill(&mut note)?;
        let note = note["content"].as_array().cloned().unwrap_or_default();
        Status { word, jira: &jira }.edit(key, |doc| Ok(Self::with_note(doc, note)))
    }
}
