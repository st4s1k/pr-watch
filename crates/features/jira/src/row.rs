use prw_core::config::Settings;
use prw_core::jira::adf;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::{self, Db};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::mention::Mentions;
use crate::pulltable::PullTable;
use crate::status::Status;
use crate::wiki::Wiki;
use crate::Word;

pub(crate) struct Row<'a> {
    board: &'a dyn TicketBoard,
    conn: &'a Db,
    state_dir: &'a StateDir,
    key: &'a str,
    pr: &'a str,
    pull: Option<(String, prw_types::PrNumber)>,
    dry_run: bool,
}

impl<'a> Row<'a> {
    pub(crate) fn run(word: &Word, key: &str, pr: &str, file: Option<&str>) -> Reply {
        let remove = word.args().has("--remove");
        let text = match (file, remove) {
            (Some(file), false) => Some(Wiki::read(file)?),
            (None, true) => None,
            _ => return Err(usage("row <KEY> <PR> <file>|--remove [--dry-run]")),
        };
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        let row = Row {
            board: word.open_board()?,
            conn: &conn,
            state_dir: word.state_dir(),
            key,
            pr,
            pull: Self::pull_named(word, pr),
            dry_run: word.args().has("--dry-run"),
        };
        match text {
            Some(text) => row.put(&text),
            None => row.take_off(),
        }
    }

    fn pull_named(word: &Word, pr: &str) -> Option<(String, prw_types::PrNumber)> {
        let (name, number) = pr.rsplit_once('#')?;
        let number = prw_types::PrNumber::new(number.trim().parse().ok()?);
        let repo = Settings::of(word.state_dir()).repo_called(name.trim())?;
        Some((repo.repo.to_string(), number))
    }

    fn status(&self) -> Status<'a> {
        Status {
            board: self.board,
            conn: self.conn,
            state_dir: self.state_dir,
            dry_run: self.dry_run,
        }
    }

    fn put(&self, text: &str) -> Reply {
        let row = self.new_row(text)?;
        self.status()
            .edit(self.key, |doc| self.with_row(doc, Some(row)))
    }

    fn take_off(&self) -> Reply {
        self.status().edit(self.key, |doc| self.with_row(doc, None))
    }

    fn names(&self, row: &Value) -> bool {
        let pull = self
            .pull
            .as_ref()
            .map(|(repo, number)| (repo.as_str(), *number));
        PullTable::names(row, self.pr, pull)
    }

    fn new_row(&self, text: &str) -> Result<Value, Failure> {
        let mut doc = adf::to_adf(text);
        Mentions::of(self.board).fill(&mut doc)?;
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

    fn with_row(&self, doc: &Value, row: Option<Value>) -> Result<Vec<Value>, Failure> {
        let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let Some(table) = PullTable::find(&nodes) else {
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
            .position(|one| self.names(one))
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
}

#[cfg(test)]
#[path = "tests/row.rs"]
mod tests;
