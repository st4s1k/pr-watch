//! The page's small memory, the table `memory` of `pr-watch.db`: which folds are open, never the browser's
//! localStorage. The phone and the Mac read the same rows, so a fold opened on one is open on the other.
use rusqlite::{params, Connection, OptionalExtension};

use crate::store;
use crate::wire::{usage, Failure};

fn broken(why: rusqlite::Error) -> Failure {
    usage(format!("pr-watch.db: {why}"))
}

pub fn get(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
    conn.query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
        row.get(0)
    })
    .optional()
    .map_err(broken)
}

/// Keep `value` for `key` at `now`, replacing the one before.
pub fn set(conn: &mut Connection, key: &str, value: &str, now: i64) -> Result<(), Failure> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT INTO memory (key, value, at) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, at = excluded.at",
        params![key, value, now],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}
