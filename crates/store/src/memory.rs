use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::store::broken;
use prw_core::keymap::KeyMap;
use prw_types::failure::Failure;

pub struct Memory<'a> {
    conn: &'a Connection,
}

impl<'a> Memory<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Memory { conn }
    }

    const KEYS: &'static str = "keys";

    pub fn kept_keys(&self) -> Result<KeyMap, Failure> {
        let kept = self.get(Self::KEYS)?;
        Ok(kept
            .and_then(|text| serde_json::from_str(&text).ok())
            .and_then(|value| KeyMap::parse(&value).ok())
            .unwrap_or_default())
    }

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
