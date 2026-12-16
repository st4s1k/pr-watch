use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::json;

use crate::agy::SourceId;
use crate::store::Note;
use crate::words::UsageWords;

pub(crate) const WAITS: &str = "usage-waits";
const HELD_KIND: &str = "usage-held";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub limit: &'static str,
    pub until: i64,
}

impl Held {
    pub fn refusal(&self, now: i64) -> String {
        UsageWords::waits_told(self, now)
    }

    pub fn source_week(conn: &Db, source: SourceId) -> Result<bool, Failure> {
        let note = Note {
            kind: HELD_KIND,
            key: source.held_key(),
        };
        Ok(note.get(conn)? == json!(true))
    }

    pub fn set_source_week(conn: &mut Db, source: SourceId, on: bool) -> Result<(), Failure> {
        let note = Note {
            kind: HELD_KIND,
            key: source.held_key(),
        };
        note.put(conn, &json!(on))
    }

    pub fn week(conn: &Db) -> Result<bool, Failure> {
        Self::source_week(conn, SourceId::Claude)
    }

    pub fn wait_key(source: SourceId, kind: &str) -> String {
        match source {
            SourceId::Claude => kind.to_string(),
            other => format!("{}:{kind}", other.key()),
        }
    }

    pub fn put_wait(
        conn: &mut Db,
        source: SourceId,
        kind: &str,
        limit: &str,
        until: i64,
    ) -> Result<(), Failure> {
        let key = Self::wait_key(source, kind);
        Keep::on(conn).note_put(
            WAITS,
            &key,
            &json!({"limit": limit, "until": until}).to_string(),
        )
    }

    pub fn del_wait(conn: &mut Db, source: SourceId, kind: &str) -> Result<(), Failure> {
        let key = Self::wait_key(source, kind);
        Keep::on(conn).note_del(WAITS, &key)
    }

    pub fn waiting_for(conn: &Db, source: SourceId, kind: &str, now: i64) -> Option<String> {
        let key = Self::wait_key(source, kind);
        let text = Keep::on(conn).note_get(WAITS, &key).ok().flatten()?;
        let one: serde_json::Value = serde_json::from_str(&text).ok()?;
        let (limit, until) = (one["limit"].as_str()?, one["until"].as_i64()?);
        (until > now).then(|| UsageWords::waits(limit, until, now))
    }

    pub fn waiting(conn: &Db, kind: &str, now: i64) -> Option<String> {
        Self::waiting_for(conn, SourceId::Claude, kind, now)
    }

    fn key_belongs_to(key: &str, source: SourceId) -> bool {
        match source {
            SourceId::Claude => !key.contains(':'),
            other => key
                .strip_prefix(other.key())
                .is_some_and(|rest| rest.starts_with(':')),
        }
    }

    pub fn waits_line_for(conn: &Db, source: SourceId, now: i64) -> Result<String, Failure> {
        let mut soonest: Option<(String, i64)> = None;
        for (key, text) in Keep::on(conn).notes(WAITS)? {
            if !Self::key_belongs_to(&key, source) {
                continue;
            }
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

    pub fn waits_line(conn: &Db, now: i64) -> Result<String, Failure> {
        let mut soonest: Option<(String, i64)> = None;
        for (_, text) in Keep::on(conn).notes(WAITS)? {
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
