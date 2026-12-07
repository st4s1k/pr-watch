use prw_core::ticketboard::TicketBoard;
use prw_types::failure::Reply;
use std::fmt::Write as _;

use crate::{failure, Word};

const MOST: usize = 10;

pub(crate) struct Search<'a> {
    board: &'a dyn TicketBoard,
    text: &'a str,
}

impl Search<'_> {
    pub(crate) fn run(word: &Word, text: &str) -> Reply {
        let board = word.open_board()?;
        Search { board, text }.found()
    }

    fn found(&self) -> Reply {
        let found = self.board.search_text(self.text, MOST).map_err(failure)?;
        let lines: String = found.into_iter().fold(String::new(), |mut out, issue| {
            let _ = writeln!(
                out,
                "{} · {} · {}",
                issue.key, issue.status.name, issue.summary
            );
            out
        });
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
