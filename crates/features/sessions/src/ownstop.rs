use prw_core::session::Tool;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde::{Deserialize, Serialize};

use crate::tail::Call;

const DB_ERROR: &str = "pr-watch.db:";
const OLD_NAME: &str = "prw";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnStopMark {
    pub state: String,
    pub word: String,
    pub tried: Option<i64>,
}

pub struct OwnStop<'a> {
    conn: &'a Db,
    id: &'a str,
}

impl<'a> OwnStop<'a> {
    pub const NOTE: &'static str = "ownstop";
    pub const WAITS: &'static str = "waits";
    pub const TOLD: &'static str = "told";
    pub const BACK: &'static str = "back";
    pub const COOLDOWN: i64 = 30 * 60;

    pub fn of(conn: &'a Db, id: &'a str) -> Self {
        Self { conn, id }
    }

    pub fn parse(raw: &str) -> Option<OwnStopMark> {
        serde_json::from_str(raw).ok()
    }

    pub fn get(&self) -> Option<OwnStopMark> {
        Keep::on(self.conn)
            .note_get(Self::NOTE, self.id)
            .ok()
            .flatten()
            .and_then(|raw| Self::parse(&raw))
    }

    pub fn put(&self, mark: &OwnStopMark) -> Result<(), Failure> {
        let value = serde_json::to_string(mark).unwrap_or_default();
        Keep::on(self.conn).note_put(Self::NOTE, self.id, &value)
    }

    pub fn clear(&self) -> Result<(), Failure> {
        Keep::on(self.conn).note_del(Self::NOTE, self.id)
    }

    pub fn is_held(&self) -> bool {
        self.get().is_some_and(|mark| mark.state == Self::WAITS)
    }

    pub fn mark_told(&self, now: i64) -> Result<(), Failure> {
        let Some(mut mark) = self.get() else {
            return Ok(());
        };
        mark.state = Self::TOLD.to_string();
        mark.tried = Some(now);
        self.put(&mark)
    }

    pub fn set_told(&self) -> Result<(), Failure> {
        self.set_state(Self::TOLD)
    }

    pub fn mark_back(&self) -> Result<(), Failure> {
        self.set_state(Self::BACK)
    }

    fn set_state(&self, state: &str) -> Result<(), Failure> {
        let Some(mut mark) = self.get() else {
            return Ok(());
        };
        mark.state = state.to_string();
        self.put(&mark)
    }

    fn command_text(what: &str) -> String {
        if let Some((_, rest)) = what.split_once(' ') {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(rest) {
                for key in ["command", "CommandLine"] {
                    if let Some(cmd) = value.get(key).and_then(serde_json::Value::as_str) {
                        return cmd.to_string();
                    }
                }
            }
        }
        what.to_string()
    }

    fn is_own_program(token: &str) -> bool {
        let base = token.rsplit(['/', '\\']).next().unwrap_or(token);
        Tool::parse(base).is_some() || base == OLD_NAME
    }

    fn own_word(what: &str) -> Option<String> {
        let text = Self::command_text(what);
        let mut tokens = text
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '{' | '}' | ',' | ';'))
            .filter(|token| !token.is_empty());
        while let Some(token) = tokens.next() {
            if Self::is_own_program(token) {
                return tokens.next().map(String::from);
            }
        }
        None
    }

    fn is_db_error(result: &str) -> bool {
        result.lines().any(|line| {
            line.trim_start()
                .split_once(": ")
                .is_some_and(|(name, rest)| {
                    Self::is_own_program(name) && rest.starts_with(DB_ERROR)
                })
        })
    }

    pub fn turn_ended(&self, last: Option<&Call>) -> Result<(), Failure> {
        let Some(call) = last else {
            return Ok(());
        };
        let matched = (call.error && Self::is_db_error(&call.result))
            .then(|| Self::own_word(&call.what))
            .flatten();
        let Some(word) = matched else {
            return match self.get() {
                Some(mut mark) if matches!(mark.state.as_str(), Self::WAITS | Self::BACK) => {
                    mark.state = Self::BACK.to_string();
                    self.put(&mark)
                }
                _ => self.clear(),
            };
        };
        let tried = self.get().and_then(|mark| mark.tried);
        self.put(&OwnStopMark {
            state: Self::WAITS.to_string(),
            word,
            tried,
        })
    }
}

#[cfg(test)]
#[path = "tests/ownstop.rs"]
mod tests;
