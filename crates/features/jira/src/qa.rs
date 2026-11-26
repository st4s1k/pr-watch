use std::fs;

use prw_core::jira::adf;
use prw_core::wire::{usage, Reply};
use serde_json::Value;

use crate::mention::Mentions;
use crate::status::Status;
use crate::Word;

pub(crate) const HEADING: &str = "For QA";

pub const NOT_YET: &str = "No: not yet";

pub(crate) struct Qa<'a> {
    pub key: &'a str,
    pub file: &'a str,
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
