use prw_answers::reviewnote::ReviewCardNote;
use prw_pr::engine::{PASS, PASS_ENDED, PASS_ENDED_AT};
use prw_pr::headsup::HeadsUp;
use prw_pr::items::{CRITERIA, SUMMARY};
use prw_pr::lastpass::LastPass;
use prw_store::door;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CriterionRow {
    pub ac: String,
    pub says: String,
    pub verdict: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub link: Option<String>,
    pub extra: Map<String, Value>,
}

impl CriterionRow {
    fn from_value(value: &Value) -> Self {
        let Some(map) = value.as_object() else {
            return Self::default();
        };
        let mut extra = map.clone();
        let ac = extra
            .remove("ac")
            .map(|v| match v {
                Value::String(s) => s,
                Value::Null => String::new(),
                other => other.to_string(),
            })
            .unwrap_or_default();
        let says = extra
            .remove("says")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        let verdict = extra
            .remove("verdict")
            .map(|v| match v {
                Value::String(s) => s,
                Value::Null => String::new(),
                other => other.to_string(),
            })
            .unwrap_or_default();
        let file = extra
            .remove("file")
            .and_then(|v| v.as_str().map(str::to_string));
        let line = extra
            .remove("line")
            .and_then(|v| v.as_u64())
            .and_then(|n| u32::try_from(n).ok());
        let link = extra
            .remove("link")
            .and_then(|v| v.as_str().map(str::to_string));
        Self {
            ac,
            says,
            verdict,
            file,
            line,
            link,
            extra,
        }
    }

    pub fn json(&self) -> Value {
        let mut map = self.extra.clone();
        map.insert("ac".into(), json!(self.ac));
        map.insert("says".into(), json!(self.says));
        map.insert("verdict".into(), json!(self.verdict));
        if let Some(file) = &self.file {
            map.insert("file".into(), json!(file));
        }
        if let Some(line) = self.line {
            map.insert("line".into(), json!(line));
        }
        map.insert("link".into(), json!(self.link));
        Value::Object(map)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CriteriaState {
    pub has_acs: bool,
    pub acs: Vec<CriterionRow>,
    pub acs_from: Option<String>,
    pub acs_key: Option<String>,
    pub acs_numbered: Option<bool>,
    pub no_criteria: Option<bool>,
}

impl CriteriaState {
    pub fn write_into(&self, shown: &mut Value) {
        let Some(map) = shown.as_object_mut() else {
            return;
        };
        if self.has_acs {
            map.insert(
                "acs".into(),
                Value::Array(self.acs.iter().map(CriterionRow::json).collect()),
            );
        } else {
            map.insert("acs".into(), Value::Null);
        }
        if let Some(from) = &self.acs_from {
            map.insert("acs_from".into(), json!(from));
        }
        if let Some(key) = &self.acs_key {
            map.insert("acs_key".into(), json!(key));
        }
        if let Some(numbered) = self.acs_numbered {
            map.insert("acs_numbered".into(), json!(numbered));
        }
        if let Some(none) = self.no_criteria {
            map.insert("noCriteria".into(), json!(none));
        }
    }
}

const REVIEW: &str = "reviewcard";
const TICKET_CHANGED: &str = "ticket-changed";
const REFS_CHANGED: &str = "refs-changed";
const TEXT_CHANGED: &str = "text-changed";
const OFFERED: &str = "review-offered";
const OFFERED_AT: &str = "review-offered-at";
const LOCK: &str = "review-lock";
const DROPPED: &str = "review-dropped";
const REVIEW_STOPPED: &str = "review-stopped";
const REVIEW_RUNS: &str = "review-runs";

#[derive(Default)]
pub struct ReviewNotes {
    pub note: ReviewCardNote,
    pub changed_since: String,
    pub offered: Option<String>,
    pub offered_at: String,
    pub lock_live: bool,
    pub dropped: Option<String>,
    pub stopped: Option<String>,
    pub stops: Vec<String>,
    pub has_runs: bool,
    pub found_in_runs: u64,
    pub by_itself: bool,
    pub reviewed_at: String,
    pub pass_head: String,
    pub pass_state: Option<(String, i64)>,
    pub criteria: Value,
    pub summary: String,
    pub last_pass: Option<LastPass>,
    pub heads_up: Vec<String>,
}

impl ReviewNotes {
    pub(crate) fn of(
        conn: &Db,
        key: &str,
        ticket: Option<&prw_types::TicketKey>,
        head: &str,
    ) -> Result<Self, Failure> {
        let runs: Vec<Value> = keep::Keep::on(conn)
            .note_get(REVIEW_RUNS, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let has_runs = !runs.is_empty();
        let found_in_runs = runs.iter().filter_map(|run| run["findings"].as_u64()).sum();
        let short_head: String = head.chars().take(7).collect();
        let mut stops: Vec<String> = if short_head.is_empty() {
            Vec::new()
        } else {
            runs.iter()
                .take_while(|run| run["outcome"] == "stopped" && run["head"] == short_head)
                .take(2)
                .map(|run| {
                    run["why"]
                        .as_str()
                        .filter(|why| !why.is_empty())
                        .unwrap_or("stopped early")
                        .to_string()
                })
                .collect()
        };
        stops.reverse();
        let mut note = Self::read_note(conn, key)?;
        Self::asking_into(conn, &mut note)?;
        Ok(Self {
            note,
            changed_since: [TICKET_CHANGED, REFS_CHANGED, TEXT_CHANGED]
                .into_iter()
                .filter_map(|kind| keep::Keep::on(conn).note_get(kind, key).ok().flatten())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            offered: keep::Keep::on(conn).note_get(OFFERED, key)?,
            offered_at: keep::Keep::on(conn)
                .note_get(OFFERED_AT, key)?
                .unwrap_or_default(),
            lock_live: keep::Keep::on(conn).note_get(LOCK, key)?.is_some(),
            dropped: keep::Keep::on(conn).note_get(DROPPED, key)?,
            stopped: keep::Keep::on(conn)
                .note_get(REVIEW_STOPPED, key)?
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|note| {
                    note["head"]
                        .as_str()
                        .filter(|head| !head.is_empty())
                        .map(str::to_string)
                }),
            stops,
            has_runs,
            found_in_runs,
            by_itself: false,
            reviewed_at: keep::Keep::on(conn)
                .note_get(PASS_ENDED_AT, key)?
                .unwrap_or_default(),
            pass_head: keep::Keep::on(conn)
                .note_get(PASS_ENDED, key)?
                .unwrap_or_default(),
            pass_state: door::Kept::read(conn, PASS, key)?.map(|kept| (kept.state, kept.since)),
            criteria: keep::Keep::on(conn)
                .note_get(CRITERIA, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .filter(|table: &Value| {
                    table["ticket"] == ticket.map_or("", prw_types::TicketKey::as_str)
                })
                .unwrap_or_default(),
            summary: keep::Keep::on(conn)
                .note_get(SUMMARY, key)?
                .unwrap_or_default(),
            last_pass: LastPass::of(conn, key)?,
            heads_up: HeadsUp::of(conn, key)?,
        })
    }

    pub fn parse_note(key: &str, raw: &str) -> ReviewCardNote {
        match serde_json::from_str(raw) {
            Ok(note) => note,
            Err(why) => {
                prw_core::log::action(&format!("review note for {key} did not parse: {why}"));
                ReviewCardNote::default()
            }
        }
    }

    pub fn read_note(conn: &Db, key: &str) -> Result<ReviewCardNote, Failure> {
        Ok(match keep::Keep::on(conn).note_get(REVIEW, key)? {
            Some(text) => Self::parse_note(key, &text),
            None => ReviewCardNote::default(),
        })
    }

    fn asking_into(conn: &Db, note: &mut ReviewCardNote) -> Result<(), Failure> {
        let Some(background) = note.background.as_mut() else {
            return Ok(());
        };
        if !background.reviewing() || background.paused.is_some() {
            return Ok(());
        }
        let asks = match background.session.as_deref() {
            Some(id) => keep::Keep::on(conn).session_asks(id)?,
            None => false,
        };
        if asks {
            background.activity.asking = true;
        }
        Ok(())
    }

    pub fn ended_after(&self, read_at: i64) -> bool {
        clock::parse(&self.reviewed_at).is_some_and(|ended| ended >= read_at)
    }

    pub fn running(&self) -> bool {
        self.note.reviewing()
    }

    pub fn queued(&self) -> bool {
        self.note.queued.is_some()
    }

    pub fn waits(&self) -> bool {
        self.lock_live || self.running() || self.queued()
    }

    pub fn offered_on(&self, head: &str) -> bool {
        self.offered
            .as_deref()
            .is_some_and(|offered| offered == head)
    }

    pub fn ready_at(&self, head: &str) -> Option<&String> {
        self.offered
            .as_deref()
            .filter(|offered| *offered == head && !self.offered_at.is_empty())
            .map(|_| &self.offered_at)
    }

    pub fn criteria_typed(&self) -> CriteriaState {
        let Some(map) = self.criteria.as_object() else {
            return CriteriaState::default();
        };
        let acs_val = map.get("acs").and_then(Value::as_array);
        CriteriaState {
            has_acs: acs_val.is_some(),
            acs: acs_val
                .into_iter()
                .flatten()
                .map(CriterionRow::from_value)
                .collect(),
            acs_from: map
                .get("acs_from")
                .and_then(Value::as_str)
                .map(str::to_string),
            acs_key: map
                .get("acs_key")
                .and_then(Value::as_str)
                .map(str::to_string),
            acs_numbered: map.get("acs_numbered").and_then(Value::as_bool),
            no_criteria: map.get("noCriteria").and_then(Value::as_bool),
        }
    }
}

#[cfg(test)]
#[path = "tests/review_notes.rs"]
mod tests;
