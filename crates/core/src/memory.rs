//! The page's small memory, the table `memory` of `pr-watch.db`: which folds are open and which keys the window has
//! changed, never the browser's localStorage. The phone and the Mac read the same rows, so a fold opened on one is open
//! on the other.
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

    /// The key a My PRs card's fold is kept by, for the web card and the native window alike: the card's own
    /// (`fold.mine.orders#12`) or a part of it, named after the card (`fold.mine.orders#12 ready`).
    fn mine_fold(card: &str) -> String {
        format!("fold.mine.{card}")
    }

    /// A My PRs card's fold part as kept: what the page wrote (`true`, `false`, or an older row's object), none when
    /// it was never pressed. `card` is the card's key, with its part after a space.
    pub fn kept_mine_fold(&self, card: &str) -> Option<serde_json::Value> {
        let text = self.get(&Self::mine_fold(card)).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    /// Keeps a My PRs card's fold, or its `part`, open or closed: the one write, for the web card and the native
    /// window alike. The caller has checked that the card exists.
    pub fn keep_mine_fold(
        &self,
        card: &str,
        part: Option<&str>,
        open: bool,
        now: i64,
    ) -> Result<(), Failure> {
        let named = match part {
            Some(part) => format!("{card} {part}"),
            None => card.to_string(),
        };
        self.set(&Self::mine_fold(&named), &open.to_string(), now)
    }

    /// The key a My PRs group's fold is kept by: the ticket or story key (`fold.group.API-7`), `none` for "No ticket".
    fn group_fold(group: &str) -> String {
        format!("fold.group.{group}")
    }

    /// A My PRs group's fold as kept: open or closed, none when it was never pressed.
    pub fn kept_group_fold(&self, group: &str) -> Option<bool> {
        let text = self.get(&Self::group_fold(group)).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    /// Keeps a My PRs group's fold open or closed. The caller has checked that the group exists and folds.
    pub fn keep_group_fold(&self, group: &str, open: bool, now: i64) -> Result<(), Failure> {
        self.set(&Self::group_fold(group), &open.to_string(), now)
    }

    /// The key a PR reviews band's fold is kept by: the band's name (`fold.band.done`).
    fn band_fold(band: &str) -> String {
        format!("fold.band.{band}")
    }

    /// A PR reviews band's fold as kept: open or closed, none when it was never pressed.
    pub fn kept_band_fold(&self, band: &str) -> Option<bool> {
        let text = self.get(&Self::band_fold(band)).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    /// Keeps a PR reviews band's fold open or closed. The caller has checked that the band exists.
    pub fn keep_band_fold(&self, band: &str, open: bool, now: i64) -> Result<(), Failure> {
        self.set(&Self::band_fold(band), &open.to_string(), now)
    }

    /// The row the window's changed keys are kept in.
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
