use prw_core::ticketboard::TicketScope;
use prw_types::failure::Reply;
use prw_types::TicketKey;

use crate::{failure, Word};

pub(crate) struct Parent<'a> {
    pub key: &'a str,
    pub parent: &'a str,
}

impl Parent<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let (key, parent): (TicketKey, TicketKey) = (self.key.parse()?, self.parent.parse()?);
        let board = word.open_board()?;
        board.set_parent(&key, &parent).map_err(failure)?;
        let issue = board
            .read_ticket(&key, TicketScope::Parent)
            .map_err(failure)?;
        Ok(format!(
            "{} parent: {}\n",
            key,
            issue
                .parent
                .as_ref()
                .map_or("", |parent| parent.key.as_str())
        ))
    }
}
