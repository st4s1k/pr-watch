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

pub fn kept(conn: &Connection, key: &str) -> Result<Vec<Hold>, Failure> {
    Ok(keep::note_get(conn, KIND, key)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// Keep `holds` as the pass's record; a reason that was held already keeps its `since`.
pub fn put(conn: &mut Connection, key: &str, mut holds: Vec<Hold>) -> Result<(), Failure> {
    let before = kept(conn, key)?;
    for hold in &mut holds {
        if let Some(old) = before.iter().find(|old| old.reason == hold.reason) {
            hold.since = old.since;
        }
    }
    if holds == before {
        return Ok(());
    }
    if holds.is_empty() {
        return keep::note_del(conn, KIND, key);
    }
    keep::note_put(
        conn,
        KIND,
        key,
        &serde_json::to_string(&holds).unwrap_or_default(),
    )
}

pub fn clear(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    put(conn, key, Vec::new())
}

/// The hold that ends last.
pub fn latest(holds: &[Hold]) -> Option<&Hold> {
    holds
        .iter()
        .max_by_key(|hold| hold.until.unwrap_or(i64::MAX))
}

fn json_of(hold: &Hold) -> Value {
    json!({
        "reason": hold.reason, "since": clock::stamp(hold.since), "until": hold.until.map(clock::stamp),
        "limit": hold.limit,
    })
}

/// The card's words for the holds: the one that wins and all of them.
pub fn card(holds: &[Hold]) -> (Value, Vec<Value>) {
    (
        latest(holds).map_or(Value::Null, json_of),
        holds.iter().map(json_of).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(reason: &str, until: Option<i64>) -> Hold {
        Hold {
            reason: reason.into(),
            since: 0,
            until,
            limit: None,
        }
    }

    #[test]
    fn the_hold_that_ends_last_wins() {
        let holds = [hold("limit", Some(100)), hold("hours", Some(900))];
        assert_eq!(latest(&holds).unwrap().reason, "hours");
        let holds = [hold("hours", Some(900)), hold("pause", None)];
        assert_eq!(latest(&holds).unwrap().reason, "pause");
        assert!(latest(&[]).is_none());
    }
}
