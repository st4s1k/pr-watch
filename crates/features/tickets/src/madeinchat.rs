use std::collections::HashSet;

use prw_store::keep;
use prw_store::store::{AsRx, Db, Rx, Tx};
use prw_types::failure::Failure;
use prw_types::TicketKey;

use crate::lostpress::LostPress;
use crate::losttickets::LostTickets;
use crate::madeinchatunread::MadeInChatUnread;

const NOTE: &str = "made-in-chat";

pub struct MadeInChat {
    keys: HashSet<String>,
    lost: LostTickets,
}

impl MadeInChat {
    pub fn keep(tx: &Tx<'_>, key: &TicketKey) -> Result<(), Failure> {
        keep::put_note(tx, NOTE, key.as_str(), "")
    }

    pub fn keep_lost_presses(tx: &Tx<'_>, presses: &[LostPress]) -> Result<(), Failure> {
        LostTickets::keep(tx, presses)
    }

    pub fn keep_if_lost(tx: &Tx<'_>, key: &TicketKey, title: &str) -> Result<(), MadeInChatUnread> {
        if Self::read_in(&tx.as_rx())?.has(key.as_str(), title) {
            Self::keep(tx, key)?;
        }
        Ok(())
    }

    pub fn read(conn: &Db) -> Result<Self, MadeInChatUnread> {
        conn.read(Self::read_in)
    }

    fn read_in(rx: &Rx<'_>) -> Result<Self, MadeInChatUnread> {
        let notes = keep::Keep::on(rx).notes(NOTE)?;
        Ok(Self {
            keys: notes.into_iter().map(|(key, _)| key).collect(),
            lost: LostTickets::read(rx)?,
        })
    }

    pub fn has(&self, key: &str, title: &str) -> bool {
        self.keys.contains(key) || self.lost.may_have(key, title)
    }
}

#[cfg(test)]
#[path = "tests/madeinchat.rs"]
mod tests;
