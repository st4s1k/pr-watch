use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::keymap::KeyMap;
use crate::store::broken;
use crate::wire::Failure;

pub struct Memory<'a> {
    conn: &'a Connection,
}

impl<'a> Memory<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Memory { conn }
    }

    const KEYS: &'static str = "keys";

    /// The window's changed keys as kept: none when the row is missing, broken or breaks a rule of `KeyMap`, and the
    /// failure when the database cannot be read, so it never passes for "no key changed" (the next change would replace
    /// the row and lose every key kept before).
    pub fn kept_keys(&self) -> Result<KeyMap, Failure> {
        let kept = self.get(Self::KEYS)?;
        Ok(kept
            .and_then(|text| serde_json::from_str(&text).ok())
            .and_then(|value| KeyMap::parse(&value).ok())
            .unwrap_or_default())
    }

    /// Keeps the window's changed keys, replacing the row whole: the same map twice leaves the same row.
    pub fn keep_keys(&self, keys: &KeyMap, now: i64) -> Result<(), Failure> {
        self.set(Self::KEYS, &keys.to_value().to_string(), now)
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

#[cfg(test)]
#[path = "tests/memory.rs"]
mod tests;
