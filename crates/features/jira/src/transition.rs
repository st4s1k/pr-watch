use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::failure::Reply;
use prw_types::TicketKey;
use std::fmt::Write as _;

use crate::{failure, Word};

pub(crate) struct Transition<'a> {
    board: &'a dyn TicketBoard,
    key: &'a str,
}

impl Transition<'_> {
    pub(crate) fn run(word: &Word, key: &str, id: Option<&str>) -> Reply {
        let board = word.open_board()?;
        Transition { board, key }.moves(id)
    }

    fn moves(&self, id: Option<&str>) -> Reply {
        let (board, key) = (self.board, self.key.parse::<TicketKey>()?);
        let mut out = String::new();
        if let Some(id) = id {
            board.move_ticket(&key, id).map_err(failure)?;
            out.push_str("applied 204\n");
        }
        let issue = board
            .read_ticket(&key, TicketScope::Status)
            .map_err(failure)?;
        let _ = writeln!(out, "{key} status: {}", issue.status.name);
        for one in board.transitions(&key).map_err(failure)? {
            let _ = writeln!(out, "  {}: {} -> {}", one.id, one.name, one.to_name);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/transition.rs"]
mod tests;
