use prw_pr::engine::{PASS, PASS_ENDED, PASS_ENDED_AT};
use prw_pr::items::CRITERIA;
use prw_store::door;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;
use serde_json::Value;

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
    pub note: Value,
    pub changed_since: String,
    pub offered: Option<String>,
    pub offered_at: String,
    pub lock_live: bool,
    pub dropped: Option<String>,
    pub stopped: Option<String>,
    pub stops: Vec<String>,
    pub has_runs: bool,
    pub reviewed_at: String,
    pub pass_head: String,
    pub pass_state: Option<(String, i64)>,
    pub criteria: Value,
}

impl ReviewNotes {
    pub(crate) fn of(
        conn: &Connection,
        key: &str,
        ticket: Option<&prw_types::TicketKey>,
        head: &str,
    ) -> Result<Self, Failure> {
        let runs: Vec<Value> = keep::Keep::on(conn)
            .note_get(REVIEW_RUNS, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let has_runs = !runs.is_empty();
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
        Ok(Self {
            note: keep::Keep::on(conn)
                .note_get(REVIEW, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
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
        })
    }

    pub fn ended_after(&self, read_at: i64) -> bool {
        clock::parse(&self.reviewed_at).is_some_and(|ended| ended >= read_at)
    }

    pub fn running(&self) -> bool {
        self.note["background"]["phase"] == "reviewing"
    }

    pub fn queued(&self) -> bool {
        !self.note["queued"].is_null()
    }

    pub fn never_ended(&self) -> bool {
        self.pass_head.is_empty() && self.reviewed_at.is_empty()
    }

    pub fn never_started(&self) -> bool {
        self.never_ended()
            && !self.waits()
            && self.stopped.is_none()
            && self.dropped.is_none()
            && !self
                .pass_state
                .as_ref()
                .is_some_and(|(state, _)| state == "queued" || state == "running")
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

    pub fn criteria_into(&self, shown: &mut Value) {
        for name in ["acs", "acs_from", "acs_key", "acs_numbered", "noCriteria"] {
            if !self.criteria[name].is_null() {
                shown[name] = self.criteria[name].clone();
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/review_notes.rs"]
mod tests;
