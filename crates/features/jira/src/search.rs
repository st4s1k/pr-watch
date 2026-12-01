use prw_core::jirarest::JiraRest;
use prw_core::wire::Reply;
use serde_json::json;
use std::fmt::Write as _;

use crate::{failure, Word};

const MOST: usize = 10;

pub(crate) struct Search<'a> {
    rest: &'a dyn JiraRest,
    text: &'a str,
}

impl Search<'_> {
    fn quoted(text: &str) -> String {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }

    pub(crate) fn run(word: &Word, text: &str) -> Reply {
        let jira = word.open()?;
        Search { rest: &jira, text }.found()
    }

    fn found(&self) -> Reply {
        let jql = format!("text ~ {}", Self::quoted(&Self::quoted(self.text)));
        let found = self
            .rest
            .search(&json!({"jql": jql, "fields": ["summary", "status"], "maxResults": MOST}))
            .map_err(failure)?;
        let lines: String = found["issues"].as_array().into_iter().flatten().fold(
            String::new(),
            |mut out, issue| {
                let fields = &issue["fields"];
                let _ = writeln!(
                    out,
                    "{} · {} · {}",
                    issue["key"].as_str().unwrap_or(""),
                    fields["status"]["name"].as_str().unwrap_or(""),
                    fields["summary"].as_str().unwrap_or("")
                );
                out
            },
        );
        Ok(if lines.is_empty() {
            format!("no ticket in Jira holds \"{}\"\n", self.text)
        } else {
            lines
        })
    }
}

#[cfg(test)]
#[path = "tests/search.rs"]
mod tests;
