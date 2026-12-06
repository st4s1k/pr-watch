use prw_core::ticketboard::TicketBoard;
use prw_core::wire::{refused, Failure, Reply};
use prw_core::TicketKey;

use crate::{failure, Match, Word};

pub(crate) struct Assign<'a> {
    pub key: &'a str,
    pub who: &'a str,
}

impl Assign<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let board = word.open_board()?;
        let key: TicketKey = self.key.parse()?;
        let (id, name) = self.account(board)?;
        board.assign_ticket(&key, &id).map_err(failure)?;
        Ok(format!("{} assignee: {name}\n", self.key))
    }

    fn account(&self, board: &dyn TicketBoard) -> Result<(String, String), Failure> {
        if self.who == "me" {
            let me = board.me().map_err(failure)?;
            return Ok((me.account_id, me.display_name));
        }
        if Match::is_account_id(self.who) {
            return Ok((self.who.to_string(), self.who.to_string()));
        }
        Match::account_on(board, self.who)
            .map_err(|unnamed| refused(format!("{} not assigned: {unnamed}.", self.key)))
    }
}
