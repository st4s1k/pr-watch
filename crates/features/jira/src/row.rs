use std::fs;

use prw_core::config::Settings;
use prw_core::jira::adf;
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Failure, Reply};
use serde_json::Value;

use crate::mention::Mentions;
use crate::status::Status;
use crate::Word;

const HEADING: &str = "Pull requests";

pub(crate) struct Row<'a> {
    pub key: &'a str,
    pub pr: &'a str,
    pub file: Option<&'a str>,
}

pub(crate) fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

impl Row<'_> {
    fn pull(&self, word: &Word) -> Option<(String, u64)> {
        let (name, number) = self.pr.rsplit_once('#')?;
        let number = number.trim().parse().ok()?;
        let repo = Settings::of(word.state_dir()).repo_called(name.trim())?;
        Some((repo.repo, number))
    }

    fn names(&self, row: &Value, pull: Option<&(String, u64)>) -> bool {
        let pr = squeezed(self.pr);
        let text = squeezed(&adf::plain(row));
        let written = text.match_indices(&pr).any(|(at, _)| {
            !text[at + pr.len()..]
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_digit())
        });
        written
            || pull.is_some_and(|(repo, number)| {
                adf::links(row)
                    .into_iter()
                    .filter_map(Repo::pull_of)
                    .any(|(linked, at)| at == *number && linked.repo.eq_ignore_ascii_case(repo))
            })
    }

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

    fn with_row(
        &self,
        doc: &Value,
        pull: Option<&(String, u64)>,
        row: Option<Value>,
    ) -> Result<Vec<Value>, Failure> {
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
        let found = rows
            .iter()
            .skip(1)
            .position(|one| self.names(one, pull))
            .map(|after_header| after_header + 1);
        match (found, row) {
            (Some(at), Some(row)) => rows[at]["content"] = row["content"].clone(),
            (None, Some(row)) => rows.push(row),
            (Some(at), None) => {
                rows.remove(at);
            }
            (None, None) => {
                return Err(refused(format!(
                    "{} has no row in {}'s Pull requests table",
                    self.pr, self.key
                )));
            }
        }
        nodes[table]["content"] = Value::Array(rows);
        Ok(nodes)
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let remove = word.args().has("--remove");
        let row = match (self.file, remove) {
            (Some(file), false) => {
                Some(fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?)
            }
            (None, true) => None,
            _ => return Err(usage("row <KEY> <PR> <file>|--remove [--dry-run]")),
        };
        let jira = word.open()?;
        let row = row.map(|text| Self::new_row(&text, &jira)).transpose()?;
        let pull = self.pull(word);
        Status { word, jira: &jira }.edit(self.key, |doc| self.with_row(doc, pull.as_ref(), row))
    }
}
