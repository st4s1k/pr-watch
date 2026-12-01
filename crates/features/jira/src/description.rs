use std::fs;

use prw_core::jirarest::JiraRest;
use prw_core::wire::{usage, Reply};
use serde_json::{json, Value};

use crate::{failure, Word};

pub(crate) struct Description<'a> {
    rest: &'a dyn JiraRest,
    key: &'a str,
}

impl Description<'_> {
    pub(crate) fn get(word: &Word, key: &str, file: &str) -> Reply {
        let jira = word.open()?;
        Description { rest: &jira, key }.save(file)
    }

    pub(crate) fn put(word: &Word, key: &str, file: &str) -> Reply {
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
        Description { rest: &jira, key }.replace(&description)
    }

    fn save(&self, file: &str) -> Reply {
        let key = self.key;
        let issue = self
            .rest
            .get(&format!("/rest/api/3/issue/{key}?fields=description"))
            .map_err(failure)?;
        fs::write(file, Word::pretty(&issue["fields"]["description"]))
            .map_err(|why| usage(format!("{file}: {why}")))?;
        Ok(format!("saved {key} description to {file}\n"))
    }

    fn replace(&self, description: &Value) -> Reply {
        let key = self.key;
        self.rest
            .put(
                &format!("/rest/api/3/issue/{key}"),
                &json!({"fields": {"description": description}}),
            )
            .map_err(failure)?;
        Ok(format!("204 {}/browse/{key}\n", self.rest.site()))
    }
}

#[cfg(test)]
#[path = "tests/description.rs"]
mod tests;
