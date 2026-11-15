//! `prw jira description <KEY> get|put <file> [--dry-run]`: the description as ADF JSON. `get` doubles as the backup.
use std::fs;

use prw_core::wire::{usage, Reply};
use serde_json::{json, Value};

use crate::{failure, Word};

/// The description of one issue, and the file it is read from or saved to.
pub(crate) struct Description<'a> {
    pub key: &'a str,
    pub file: &'a str,
}

impl Description<'_> {
    pub(crate) fn get(self, word: &Word) -> Reply {
        let (key, file) = (self.key, self.file);
        let jira = word.open()?;
        let issue = jira
            .get(&format!("/rest/api/3/issue/{key}?fields=description"))
            .map_err(failure)?;
        fs::write(file, Word::pretty(&issue["fields"]["description"]))
            .map_err(|why| usage(format!("{file}: {why}")))?;
        Ok(format!("saved {key} description to {file}\n"))
    }

    pub(crate) fn put(self, word: &Word) -> Reply {
        let (key, file) = (self.key, self.file);
        let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let description: Value = serde_json::from_str(&text)
            .map_err(|why| usage(format!("{file} is not JSON: {why}")))?;
        if description["type"] != "doc" {
            return Err(usage(format!(
                "{file} is not an ADF document (top-level type must be \"doc\")"
            )));
        }
        if word.args().has("--dry-run") {
            return Ok(format!("{}\n", Word::pretty(&description)));
        }
        let jira = word.open()?;
        jira.put(
            &format!("/rest/api/3/issue/{key}"),
            &json!({"fields": {"description": description}}),
        )
        .map_err(failure)?;
        Ok(format!("204 {}/browse/{key}\n", jira.site()))
    }
}
