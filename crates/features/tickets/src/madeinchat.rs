use std::collections::HashSet;

use prw_store::keep;
use prw_store::store::{Db, Tx};
use prw_types::failure::Failure;
use prw_types::TicketKey;

const NOTE: &str = "made-in-chat";

pub struct MadeInChat(HashSet<String>);

impl MadeInChat {
    pub fn keep(tx: &Tx<'_>, key: &TicketKey) -> Result<(), Failure> {
        keep::put_note(tx, NOTE, key.as_str(), "")
    }

    pub fn read(conn: &Db) -> Result<Self, Failure> {
        let notes = keep::Keep::on(conn).notes(NOTE)?;
        Ok(Self(notes.into_iter().map(|(key, _)| key).collect()))
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.contains(key)
    }
}
