use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::json;

use crate::store::Note;
use crate::words::UsageWords;

pub(crate) const WAITS: &str = "usage-waits";
pub(crate) const WEEK_HELD: Note = Note {
    kind: "usage-held",
    key: "week",
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub limit: &'static str,
    pub until: i64,
}

impl Held {
    pub fn refusal(&self, now: i64) -> String {
        UsageWords::waits_told(self, now)
    }

    pub fn week(conn: &Db) -> Result<bool, Failure> {
        Ok(WEEK_HELD.get(conn)? == json!(true))
    }

    pub fn waiting(conn: &Db, kind: &str, now: i64) -> Option<String> {
        let text = prw_store::keep::Keep::on(conn)
            .note_get(WAITS, kind)
            .ok()
            .flatten()?;
        let one: serde_json::Value = serde_json::from_str(&text).ok()?;
        let (limit, until) = (one["limit"].as_str()?, one["until"].as_i64()?);
        (until > now).then(|| UsageWords::waits(limit, until, now))
    }

    pub fn waits_line(conn: &Db, now: i64) -> Result<String, Failure> {
        let mut soonest: Option<(String, i64)> = None;
        for (_, text) in prw_store::keep::Keep::on(conn).notes(WAITS)? {
            let one: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            if let (Some(limit), Some(until)) = (one["limit"].as_str(), one["until"].as_i64()) {
                if until > now && soonest.as_ref().is_none_or(|(_, best)| until < *best) {
                    soonest = Some((limit.to_string(), until));
                }
            }
        }
        Ok(soonest.map_or_else(String::new, |(limit, until)| {
            UsageWords::waits(&limit, until, now)
        }))
    }
}
