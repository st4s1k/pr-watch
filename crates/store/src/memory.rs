use crate::store::{broken, params, Db};
use prw_core::keymap::KeyMap;
use prw_types::failure::Failure;

pub struct Memory<'a> {
    conn: &'a Db,
}

impl<'a> Memory<'a> {
    pub fn on(conn: &'a Db) -> Self {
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
            .rx()
            .query_opt("SELECT value FROM memory WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .map_err(broken)
    }

    pub fn set(&self, key: &str, value: &str, now: i64) -> Result<(), Failure> {
        self.conn.write_tracked(None, |tx| {
            tx.exec(
                "INSERT INTO memory (key, value, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value, at = excluded.at",
                params![key, value, now],
            )
            .map_err(broken)?;
            Ok(())
        })
    }
}

#[cfg(test)]
#[path = "tests/memory.rs"]
mod tests;
