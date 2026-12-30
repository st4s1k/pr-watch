use std::fs;
use std::path::Path;

use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::{usage, Reply};
use prw_types::safefile::SafeFile;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::{failure, Word};

pub(crate) struct Description<'a> {
    board: &'a dyn TicketBoard,
    key: &'a str,
}

impl Description<'_> {
    pub(crate) fn get(word: &Word, key: &str, file: &str) -> Reply {
        let board = word.open_board()?;
        Description { board, key }.save(file)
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
        let board = word.open_board()?;
        Description { board, key }.replace(&description)
    }

    fn save(&self, file: &str) -> Reply {
        let key: TicketKey = self.key.parse()?;
        let issue = self
            .board
            .read_ticket(&key, TicketScope::Description)
            .map_err(failure)?;
        SafeFile::write_private(Path::new(file), Word::pretty(&issue.description).as_bytes())
            .map_err(|why| usage(format!("{file}: {why}")))?;
        Ok(format!("saved {key} description to {file}\n"))
    }

    fn replace(&self, description: &Value) -> Reply {
        let key: TicketKey = self.key.parse()?;
        self.board
            .edit_ticket(
                &key,
                &TicketFields::from(json!({"description": description})),
            )
            .map_err(failure)?;
        Ok(format!("204 {}/browse/{key}\n", self.board.site()))
    }
}

#[cfg(test)]
#[path = "tests/description.rs"]
mod tests;
