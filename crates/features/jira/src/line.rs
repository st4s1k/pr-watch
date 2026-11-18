//! `prw jira line <story> "<section>" <old-line-match> <file> [--dry-run]`: one line of the status comment. A line is
//! one paragraph or one list item under the heading of that name, up to the next heading. The file holds the new line;
//! PR Watch replaces the one line whose text holds the match (spaces squeezed as `row` does), and refuses when none or
//! several do. Every other node of the comment (other lines, rows, smart links, mentions) is sent back as it was.
use std::fs;

use prw_core::jira::adf;
use prw_core::wire::{refused, usage, Failure, Reply};
use serde_json::Value;

use crate::mention::Mentions;
use crate::row::squeezed;
use crate::status::Status;
use crate::Word;

/// One line of one section, to be replaced by the file's.
pub(crate) struct Line<'a> {
    pub key: &'a str,
    pub section: &'a str,
    pub old: &'a str,
    pub file: &'a str,
}

/// Where a line sits: a top-level node, and a list item of it when it is one.
type Place = (usize, Option<usize>);

impl Line<'_> {
    /// The file's one paragraph.
    fn new_line(text: &str, jira: &prw_core::jira::Jira) -> Result<Value, Failure> {
        let mut doc = adf::to_adf(text);
        Mentions::of(jira).fill(&mut doc)?;
        match doc["content"].as_array().map(Vec::as_slice) {
            Some([one]) if one["type"] == "paragraph" => Ok(one.clone()),
            _ => Err(usage("the file holds one line: a single paragraph")),
        }
    }

    fn holds(&self, node: &Value) -> bool {
        squeezed(&adf::plain(node)).contains(&squeezed(self.old))
    }

    /// The places of the section's lines that hold the match.
    fn matches(&self, nodes: &[Value], from: usize, to: usize) -> Vec<Place> {
        let mut found = Vec::new();
        for (at, node) in nodes.iter().enumerate().take(to).skip(from) {
            if node["type"] == "paragraph" {
                if self.holds(node) {
                    found.push((at, None));
                }
            } else if node["type"] == "bulletList" || node["type"] == "orderedList" {
                let items = node["content"].as_array().into_iter().flatten();
                found.extend(
                    items
                        .enumerate()
                        .filter(|(_, item)| self.holds(item))
                        .map(|(item, _)| (at, Some(item))),
                );
            }
        }
        found
    }

    /// `doc`'s nodes with the one line of the section that holds the match replaced by `line`.
    fn with_line(&self, doc: &Value, line: Value) -> Result<Vec<Value>, Failure> {
        let (section, old) = (self.section, self.old);
        let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let heading = nodes.iter().position(|node| {
            node["type"] == "heading" && adf::plain(node).trim().eq_ignore_ascii_case(section)
        });
        let Some(heading) = heading else {
            return Err(refused(format!(
                "{} has no {section} heading in its status comment",
                self.key
            )));
        };
        let end = nodes[heading + 1..]
            .iter()
            .position(|node| node["type"] == "heading")
            .map_or(nodes.len(), |next| heading + 1 + next);
        match self.matches(&nodes, heading + 1, end).as_slice() {
            [] => Err(refused(format!("No line under {section} holds {old:?}"))),
            [(at, None)] => {
                nodes[*at] = line;
                Ok(nodes)
            }
            [(at, Some(item))] => {
                nodes[*at]["content"][*item]["content"] = Value::Array(vec![line]);
                Ok(nodes)
            }
            many => Err(refused(format!(
                "{} lines under {section} hold {old:?}. Give more of the line.",
                many.len()
            ))),
        }
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let file = self.file;
        let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let jira = word.open()?;
        let line = Self::new_line(&text, &jira)?;
        Status { word, jira: &jira }.edit(self.key, |doc| self.with_line(doc, line))
    }
}
