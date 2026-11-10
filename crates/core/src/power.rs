//! The on and off switches of one state folder, as pr-watch.db keeps them: Shut down and Power on, which hold after
//! a restart, and the check that runs now.
use std::path::Path;

use serde_json::Value;

use crate::wire::{usage, Failure};
use crate::{clock, keep, paths, store};

const KEY: &str = "power";
const SINCE: &str = "power-since";
const OFF: &str = "off";

/// The key of the check's steps: the loop keeps them whole as the check goes, with when it began and ended.
pub const CHECK: &str = "check-steps";

/// A check that began this long ago and never ended has died: it is not running for ever.
const CHECK_LIMIT: i64 = 15 * 60;

/// The switches of the state folder `state_dir`.
pub struct Power<'a> {
    state_dir: &'a Path,
}

impl<'a> Power<'a> {
    pub fn of(state_dir: &'a Path) -> Self {
        Power { state_dir }
    }

    /// True when the person shut PR Watch down.
    pub fn is_off(&self) -> bool {
        self.kept(KEY).is_some_and(|value| value == OFF)
    }

    /// Since when PR Watch is shut down; None when it is on, or when it was shut down before the time was kept.
    pub fn off_since(&self) -> Option<i64> {
        self.kept(SINCE).and_then(|text| text.parse().ok())
    }

    /// Keep the power: `on` false is Shut down, and when.
    pub fn set(&self, on: bool) -> Result<(), Failure> {
        let mut conn = store::open(&paths::db(self.state_dir)).map_err(usage)?;
        if !on && !self.is_off() {
            keep::serve_put(&mut conn, SINCE, &clock::now().to_string())?;
        }
        keep::serve_put(&mut conn, KEY, if on { "on" } else { OFF })
    }

    /// True while a check runs: it began, did not end, and began less than `CHECK_LIMIT` ago.
    pub fn checking(&self, now: i64) -> bool {
        self.kept(CHECK)
            .and_then(|text| serde_json::from_str(&text).ok())
            .is_some_and(|round| runs(&round, now))
    }

    fn kept(&self, key: &str) -> Option<String> {
        let conn = store::open(&paths::db(self.state_dir)).ok()?;
        keep::serve_get(&conn, key).ok().flatten()
    }
}

fn runs(round: &Value, now: i64) -> bool {
    round["endedAt"].is_null()
        && round["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|began| (0..CHECK_LIMIT).contains(&(now - began)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_check_runs_from_its_start_to_its_end_or_a_quarter_hour() {
        let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
        let round = |ended: Value| json!({"startedAt": clock::stamp(began), "endedAt": ended});
        assert!(runs(&round(Value::Null), began + 60));
        assert!(!runs(&round(json!(clock::stamp(began + 30))), began + 60));
        assert!(!runs(&round(Value::Null), began + CHECK_LIMIT));
        assert!(!runs(&json!({}), began));
    }
}
