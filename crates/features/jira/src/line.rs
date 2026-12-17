use std::ops::Range;

use prw_core::jira::adf;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::{self, Db};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::mention::Mentions;
use crate::pulltable::squeezed;
use crate::section::{Place, Section};
use crate::status::Status;
use crate::wiki::Wiki;
use crate::Word;

pub(crate) struct Line<'a> {
    board: &'a dyn TicketBoard,
    conn: &'a Db,
    state_dir: &'a StateDir,
    key: &'a str,
    section: &'a str,
    old: &'a str,
    dry_run: bool,
}

type Found = (Vec<Value>, Place, Range<usize>);

impl<'a> Line<'a> {
    pub(crate) fn run(
        word: &Word,
        key: &str,
        section: &str,
        old: &str,
        file: Option<&str>,
    ) -> Reply {
        let remove = word.args().has("--remove");
        let text = match (file, remove) {
            (Some(file), false) => Some(Wiki::read(file)?),
            (None, true) => None,
            _ => {
                return Err(usage(
                    "line <KEY> <section> <old-line-match> <file>|--remove [--dry-run]",
                ))
            }
        };
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        let line = Line {
            board: word.open_board()?,
            conn: &conn,
            state_dir: word.state_dir(),
            key,
            section,
            old,
            dry_run: word.args().has("--dry-run"),
        };
        match text {
            Some(text) => line.replace(&text),
            None => line.remove(),
        }
    }

    fn status(&self) -> Status<'a> {
        Status {
            board: self.board,
            conn: self.conn,
            state_dir: self.state_dir,
            dry_run: self.dry_run,
        }
    }

    fn replace(&self, text: &str) -> Reply {
        let line = self.new_line(text)?;
        self.status()
            .edit(self.key, |doc| self.with_line(doc, line))
    }

    fn remove(&self) -> Reply {
        self.status().edit(self.key, |doc| self.without_line(doc))
    }

    fn new_line(&self, text: &str) -> Result<Value, Failure> {
        let mut doc = adf::to_adf(text);
        Mentions::of(self.board).fill(&mut doc)?;
        match doc["content"].as_array().map(Vec::as_slice) {
            Some([one]) if one["type"] == "paragraph" => Ok(one.clone()),
            _ => Err(usage("the file holds one line: a single paragraph")),
        }
    }

    fn found(&self, doc: &Value) -> Result<Found, Failure> {
        let (section, old) = (self.section, self.old);
        let nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let section_of = Section { name: section };
        let Some(bounds) = section_of.bounds(&nodes) else {
            return Err(refused(format!(
                "{} has no {section} heading in its status comment",
                self.key
            )));
        };
        let want = squeezed(old);
        let holds = |node: &Value| squeezed(&adf::plain(node)).contains(&want);
        match Section::places(&nodes, bounds.clone(), holds).as_slice() {
            [] => Err(refused(format!("No line under {section} holds {old:?}"))),
            [place] => Ok((nodes, *place, bounds)),
            many => Err(refused(format!(
                "{} lines under {section} hold {old:?}. Give more of the line.",
                many.len()
            ))),
        }
    }

    fn with_line(&self, doc: &Value, line: Value) -> Result<Vec<Value>, Failure> {
        let (mut nodes, (at, item), _) = self.found(doc)?;
        match item {
            None => nodes[at] = line,
            Some(item) => nodes[at]["content"][item]["content"] = Value::Array(vec![line]),
        }
        Ok(nodes)
    }

    fn without_line(&self, doc: &Value) -> Result<Vec<Value>, Failure> {
        let (nodes, place, bounds) = self.found(doc)?;
        Ok(Section::without(nodes, &[place], bounds))
    }
}

#[cfg(test)]
#[path = "tests/line.rs"]
mod tests;
