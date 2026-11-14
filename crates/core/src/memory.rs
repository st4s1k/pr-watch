//! The page's small memory, the table `memory` of `pr-watch.db`: which folds are open, never the browser's
//! localStorage. The phone and the Mac read the same rows, so a fold opened on one is open on the other.
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::store::broken;
use crate::wire::Failure;

pub struct Memory<'a> {
    conn: &'a Connection,
}

impl<'a> Memory<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Memory { conn }
    }

    pub fn get(&self, key: &str) -> Result<Option<String>, Failure> {
        self.conn
            .query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
            .map_err(broken)
    }

    /// Keep `value` for `key` at `now`, replacing the one before.
    pub fn set(&self, key: &str, value: &str, now: i64) -> Result<(), Failure> {
        let tx = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)
            .map_err(broken)?;
        tx.execute(
            "INSERT INTO memory (key, value, at) VALUES (?1, ?2, ?3)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value, at = excluded.at",
            params![key, value, now],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)
    }
}
