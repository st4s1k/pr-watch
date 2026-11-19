//! One held record per pass: each reason it cannot start or go on (limit, hours, pause, network, usage), with when it
//! began and when it ends. The hold that ends last wins, and the card names it; a hold with no end (a Pause waits for
//! you) wins over every other.
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_core::{clock, keep};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const KIND: &str = "hold";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub reason: String,
    pub since: i64,
    /// None: until you say so.
    pub until: Option<i64>,
    /// The limit of Settings › Usage that holds it (`week budget`), for the reason `usage`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
}

impl Hold {
    pub fn kept(conn: &Connection, key: &str) -> Result<Vec<Hold>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(KIND, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    /// Keep `holds` as the pass's record; a reason that was held already keeps its `since`.
    pub fn put(conn: &mut Connection, key: &str, mut holds: Vec<Hold>) -> Result<(), Failure> {
        let before = Self::kept(conn, key)?;
        for hold in &mut holds {
            if let Some(old) = before.iter().find(|old| old.reason == hold.reason) {
                hold.since = old.since;
            }
        }
        if holds == before {
            return Ok(());
        }
        if holds.is_empty() {
            return keep::Keep::on(conn).note_del(KIND, key);
        }
        keep::Keep::on(conn).note_put(
            KIND,
            key,
            &serde_json::to_string(&holds).unwrap_or_default(),
        )
    }

    pub fn clear(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        Self::put(conn, key, Vec::new())
    }

    /// The hold that ends last.
    pub fn latest(holds: &[Hold]) -> Option<&Hold> {
        holds
            .iter()
            .max_by_key(|hold| hold.until.unwrap_or(i64::MAX))
    }

    fn json(&self) -> Value {
        json!({
            "reason": self.reason, "since": clock::stamp(self.since), "until": self.until.map(clock::stamp),
            "limit": self.limit,
        })
    }

    /// The card's words for the holds: the one that wins and all of them.
    pub fn card(holds: &[Hold]) -> (Value, Vec<Value>) {
        (
            Self::latest(holds).map_or(Value::Null, Self::json),
            holds.iter().map(Self::json).collect(),
        )
    }
}

#[cfg(test)]
#[path = "tests/holds.rs"]
mod tests;
