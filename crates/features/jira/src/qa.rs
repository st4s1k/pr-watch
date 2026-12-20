use prw_core::jira::adf;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::{self, Db};
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::byhand::ByHand;
use crate::mention::Mentions;
use crate::status::Status;
use crate::wiki::Wiki;
use crate::words::Words;
use crate::wordsup::WordsUp;
use crate::Word;

pub(crate) const HEADING: &str = "For QA";

pub const NOT_YET: &str = "No: not yet";

pub(crate) struct Qa<'a> {
    board: &'a dyn TicketBoard,
    conn: &'a Db,
    state_dir: &'a StateDir,
    key: &'a str,
    dry_run: bool,
}

impl Qa<'_> {
    pub(crate) fn first(body: &mut Value) {
        let has = body["content"].as_array().is_some_and(|nodes| {
            nodes.iter().any(|node| {
                Self::is_heading(node) && adf::plain(node).trim().eq_ignore_ascii_case(HEADING)
            })
        });
        if has {
            let note = adf::to_adf(NOT_YET)["content"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            body["content"] = Value::Array(Self::with_note(body, note));
        }
    }

    fn is_heading(node: &Value) -> bool {
        node["type"] == "heading"
    }

    pub(crate) fn with_note(doc: &Value, note: Vec<Value>) -> Vec<Value> {
        let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
        let at = nodes.iter().position(|node| {
            Self::is_heading(node) && adf::plain(node).trim().eq_ignore_ascii_case(HEADING)
        });
        let Some(at) = at else {
            nodes.extend(
                adf::to_adf(&format!("#### {HEADING}"))["content"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            );
            nodes.extend(note);
            return nodes;
        };
        let end = nodes[at + 1..]
            .iter()
            .position(Self::is_heading)
            .map_or(nodes.len(), |next| at + 1 + next);
        let kept: Vec<Value> = nodes[at + 1..end]
            .iter()
            .filter(|node| ByHand::is_line(node))
            .cloned()
            .collect();
        nodes.splice(at + 1..end, note.into_iter().chain(kept));
        nodes
    }

    pub(crate) fn run(word: &Word, key: &str, file: &str) -> Reply {
        let text = Wiki::read(file)?;
        let board = word.open_board()?;
        let conn = store::open(&word.state_dir().db()).map_err(usage)?;
        Qa {
            board,
            conn: &conn,
            state_dir: word.state_dir(),
            key,
            dry_run: word.args().has("--dry-run"),
        }
        .write(adf::to_adf(&text))
    }

    fn write(&self, mut note: Value) -> Reply {
        Mentions::of(self.board).fill(&mut note)?;
        let plain = adf::plain(&note);
        let note = note["content"].as_array().cloned().unwrap_or_default();
        let reply = Status {
            board: self.board,
            conn: self.conn,
            state_dir: self.state_dir,
            dry_run: self.dry_run,
        }
        .edit(self.key, |doc| Ok(Self::with_note(doc, note)))?;
        if !self.dry_run {
            let story = WordsUp::story(self.conn, self.key)?;
            let empty = plain
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .is_none_or(|line| line.eq_ignore_ascii_case(NOT_YET));
            if empty {
                Words::clear_qa(self.conn, &story);
            } else {
                Words::mark_qa_written(self.conn, &story)?;
            }
        }
        Ok(reply)
    }
}

#[cfg(test)]
#[path = "tests/qa.rs"]
mod tests;
