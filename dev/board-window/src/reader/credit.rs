// The API credit's dollars (state/api-credit.json, kept by Switches::spend): what this week's sessions cost, and what
// was spent since the credit went on. No file is none; a file that is wrong is a reason in red.
use super::Kept;
use crate::error::Error;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Credit {
    /// Dollars the sessions at or after the week's start cost
    pub week: f64,
    /// Dollars spent since the credit went on
    pub spent: f64,
}

impl Credit {
    /// The credit of the file's JSON; the week starts at `from`, seconds since 1970
    pub fn of(json: &Value, from: i64) -> Result<Credit, Error> {
        let bad = |what: &str| Error::Unread(format!("state/api-credit.json: {what}"));
        // a record that holds only "used_up_at" has no dollars yet: none is 0, as the writer reads it
        let spent = match &json["spent"] {
            Value::Null => 0.0,
            n => n.as_f64().ok_or_else(|| bad("spent is not a number"))?,
        };
        let none = vec![];
        let list = match &json["sessions"] {
            Value::Null => &none,
            l => l.as_array().ok_or_else(|| bad("sessions is not a list"))?,
        };
        let mut week = 0.0;
        for s in list {
            let at = s["at"]
                .as_str()
                .and_then(|a| a.parse::<Timestamp>().ok())
                .ok_or_else(|| bad("a session has no good time"))?;
            let usd = s["usd"]
                .as_f64()
                .ok_or_else(|| bad("a session has no good dollars"))?;
            if at.as_second() >= from {
                week += usd;
            }
        }
        Ok(Credit { week, spent })
    }
}

/// state/api-credit.json in `state`: none when there is no file, a reason when it cannot be read
pub fn read(kept: &mut Kept, state: &Path, from: i64) -> Result<Option<Credit>, Error> {
    let path = state.join("api-credit.json");
    let Some(text) = kept.read(&path) else {
        return if path.exists() {
            Err(Error::Unread("state/api-credit.json cannot be read".into()))
        } else {
            Ok(None)
        };
    };
    let json = serde_json::from_str::<Value>(&text)
        .map_err(|e| Error::Unread(format!("state/api-credit.json is not JSON: {e}")))?;
    Credit::of(&json, from).map(Some)
}
