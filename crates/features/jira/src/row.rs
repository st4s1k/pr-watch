use prw_core::config::Settings;
use prw_core::jira::adf;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::{self, Connection};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::settings::Repo;
use serde_json::Value;

use crate::mention::Mentions;
use crate::status::Status;
use crate::wiki::Wiki;
use crate::Word;

const HEADING: &str = "Pull requests";

pub(crate) struct Row<'a> {
    board: &'a dyn TicketBoard,
    conn: &'a Connection,
    key: &'a str,
    pr: &'a str,
    pull: Option<(String, prw_types::PrNumber)>,
    dry_run: bool,
}

pub(crate) fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

impl<'a> Row<'a> {
    pub(crate) fn run(word: &Word, key: &str, pr: &str, file: Option<&str>) -> Reply {
        let remove = word.args().has("--remove");
        let text = match (file, remove) {
            (Some(file), false) => Some(Wiki::read(file)?),
            (None, true) => None,
            _ => return Err(usage("row <KEY> <PR> <file>|--remove [--dry-run]")),
        };
        let board = word.open_board()?;
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        let row = Row {
            board,
            conn: &conn,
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
        let pr = squeezed(self.pr);
        let text = squeezed(&adf::plain(row));
        let written = text.match_indices(&pr).any(|(at, _)| {
            !text[at + pr.len()..]
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_digit())
        });
        written
            || self.pull.as_ref().is_some_and(|(repo, number)| {
                adf::links(row)
                    .into_iter()
                    .filter_map(Repo::pull_of)
                    .any(|(linked, at)| {
                        at == *number && linked.repo.as_str().eq_ignore_ascii_case(repo)
                    })
            })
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
