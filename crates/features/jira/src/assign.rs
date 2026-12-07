use prw_core::ticketboard::TicketBoard;
use prw_types::failure::{refused, Failure, Reply};
use prw_types::{AccountId, TicketKey};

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

    fn account(&self, board: &dyn TicketBoard) -> Result<(AccountId, String), Failure> {
        if self.who == "me" {
            let me = board.me().map_err(failure)?;
            let id = me.account_id.ok_or_else(|| {
                refused(format!(
                    "{} not assigned: your Jira account id is unknown.",
                    self.key
                ))
            })?;
            return Ok((id, me.display_name));
        }
        if Match::is_account_id(self.who) {
            return Ok((self.who.parse()?, self.who.to_string()));
        }
        Match::account_on(board, self.who)
            .map_err(|unnamed| refused(format!("{} not assigned: {unnamed}.", self.key)))
    }
}
