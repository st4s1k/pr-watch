use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::worded::AsWord;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const KIND: &str = "hold";

prw_types::worded! {
    Reason {
        Plan = "plan",
        Usage = "usage",
        Hours = "hours",
        Limit = "limit",
        Quiet = "quiet",
        Pause = "pause",
        Network = "network",
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    #[serde(with = "AsWord")]
    pub reason: Reason,
    pub since: i64,
    pub until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
}

impl Hold {
    pub fn kept(conn: &Db, key: &str) -> Result<Vec<Hold>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(KIND, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    pub fn put(conn: &mut Db, key: &str, mut holds: Vec<Hold>) -> Result<(), Failure> {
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

    pub fn upsert(conn: &mut Db, key: &str, hold: Hold) -> Result<(), Failure> {
        let mut holds = Self::kept(conn, key)?;
        holds.retain(|existing| existing.reason != hold.reason);
        holds.push(hold);
        Self::put(conn, key, holds)
    }

    pub fn clear(conn: &mut Db, key: &str) -> Result<(), Failure> {
        Self::put(conn, key, Vec::new())
    }

    pub fn latest(holds: &[Hold]) -> Option<&Hold> {
        holds
            .iter()
            .max_by_key(|hold| hold.until.unwrap_or(i64::MAX))
    }

    pub fn is_long(&self) -> bool {
        match self.reason {
            Reason::Plan | Reason::Usage | Reason::Hours | Reason::Limit => true,
            Reason::Quiet | Reason::Pause | Reason::Network => false,
        }
    }

    fn json(&self) -> Value {
        json!({
            "reason": self.reason.as_str(), "since": clock::stamp(self.since), "until": self.until.map(clock::stamp),
            "limit": self.limit,
        })
    }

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
