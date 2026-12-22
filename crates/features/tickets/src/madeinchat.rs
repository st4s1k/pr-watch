use std::collections::HashSet;

use prw_store::keep;
use prw_store::store::{Db, Tx};
use prw_types::failure::Failure;
use prw_types::TicketKey;

use crate::lostpress::LostPress;

const NOTE: &str = "made-in-chat";

pub struct MadeInChat {
    keys: HashSet<String>,
    lost: Vec<LostPress>,
}

impl MadeInChat {
    pub fn keep(tx: &Tx<'_>, key: &TicketKey) -> Result<(), Failure> {
        keep::put_note(tx, NOTE, key.as_str(), "")
    }

    pub fn read(conn: &Db) -> Result<Self, Failure> {
        conn.read(|rx| {
            let notes = keep::Keep::on(rx).notes(NOTE)?;
            Ok(Self {
                keys: notes.into_iter().map(|(key, _)| key).collect(),
                lost: LostPress::of_all_drafts(rx)?,
            })
        })
    }

    pub fn has(&self, key: &str, title: &str) -> bool {
        self.keys.contains(key)
            || self
                .lost
                .iter()
                .any(|press| press.may_have_made(key, title))
    }
}

#[cfg(test)]
#[path = "tests/madeinchat.rs"]
mod tests;
