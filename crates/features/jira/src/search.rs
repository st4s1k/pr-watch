use prw_core::wire::Reply;
use serde_json::json;

use crate::{failure, Word};

const MOST: usize = 10;

pub(crate) struct Search<'a> {
    pub text: &'a str,
}

impl Search<'_> {
    fn quoted(text: &str) -> String {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let jql = format!("text ~ {}", Self::quoted(&Self::quoted(self.text)));
        let found = word
            .open()?
            .search(&json!({"jql": jql, "fields": ["summary", "status"], "maxResults": MOST}))
            .map_err(failure)?;
        let lines: String = found["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|issue| {
                let fields = &issue["fields"];
                format!(
                    "{} · {} · {}\n",
                    issue["key"].as_str().unwrap_or(""),
                    fields["status"]["name"].as_str().unwrap_or(""),
                    fields["summary"].as_str().unwrap_or("")
                )
            })
            .collect();
        Ok(if lines.is_empty() {
            format!("no ticket in Jira holds \"{}\"\n", self.text)
        } else {
            lines
        })
    }
}
