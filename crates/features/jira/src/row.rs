//! `prw jira row <story> <PR> <file> [--dry-run]`: one PR's row of the status comment's Pull requests table. The file
//! holds one markdown table row; PR Watch replaces the cells of the row that names the PR (`orders#207` matches a cell
//! reading `orders #207`, never `orders#2070`), or adds the row at the table's end when none does, in place. Every
//! other node of the comment (other rows, smart links, mentions) is sent back as it was.
use std::fs;

use prw_core::jira::adf;
use prw_core::wire::{refused, usage, Failure, Reply};
use serde_json::Value;

use crate::mention::Mentions;
use crate::status::Status;
use crate::Word;

const HEADING: &str = "Pull requests";

/// The row of one PR, from the file.
pub(crate) struct Row<'a> {
    pub key: &'a str,
    pub pr: &'a str,
    pub file: &'a str,
}

pub(crate) fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

impl Row<'_> {
    /// Whether the row's text names the PR: its squeezed text holds the PR, not followed by a digit.
    fn names(&self, row: &Value) -> bool {
        let pr = squeezed(self.pr);
        let text = squeezed(&adf::plain(row));
        text.match_indices(&pr).any(|(at, _)| {
            !text[at + pr.len()..]
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_digit())
        })
    }

    /// The file's one table row, its cells made body cells.
    fn new_row(text: &str, jira: &prw_core::jira::Jira) -> Result<Value, Failure> {
        let mut doc = adf::to_adf(text);
        Mentions::of(jira).fill(&mut doc)?;
        let rows = doc["content"]
            .as_array()
            .filter(|nodes| nodes.len() == 1 && nodes[0]["type"] == "table")
            .map(|nodes| nodes[0]["content"].clone())
            .and_then(|rows| rows.as_array().filter(|rows| rows.len() == 1).cloned());
        let Some(mut row) = rows.map(|mut rows| rows.remove(0)) else {
            return Err(usage("the file holds one markdown table row, `| a | b |`"));
        };
        for cell in row["content"].as_array_mut().into_iter().flatten() {
            cell["type"] = "tableCell".into();
        }
        Ok(row)
    }

    /// `doc`'s nodes with the PR's row of the table under the Pull requests heading replaced by `row`, or `row` added.
    fn with_row(&self, doc: &Value, row: Value) -> Result<Vec<Value>, Failure> {
        let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let heading = nodes.iter().position(|node| {
            node["type"] == "heading" && adf::plain(node).trim().eq_ignore_ascii_case(HEADING)
        });
        let table = heading.and_then(|at| {
            nodes[at + 1..]
                .iter()
                .take_while(|node| node["type"] != "heading")
                .position(|node| node["type"] == "table")
                .map(|next| at + 1 + next)
        });
        let Some(table) = table else {
            return Err(refused(format!(
                "{} has no Pull requests table in its status comment",
                self.key
            )));
        };
        let mut rows = nodes[table]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        // the first row is the header: only the rows after it can be the PR's
        match rows.iter().skip(1).position(|one| self.names(one)) {
            Some(at) => rows[at + 1]["content"] = row["content"].clone(),
            None => rows.push(row),
        }
        nodes[table]["content"] = Value::Array(rows);
        Ok(nodes)
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let file = self.file;
        let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let jira = word.open()?;
        let row = Self::new_row(&text, &jira)?;
        Status { word, jira: &jira }.edit(self.key, |doc| self.with_row(doc, row))
    }
}
