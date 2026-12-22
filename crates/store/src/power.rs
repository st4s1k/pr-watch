use serde_json::Value;

use crate::{keep, store};
use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

const KEY: &str = "power";
const SINCE: &str = "power-since";
const OFF: &str = "off";

pub const CHECK: &str = "check-steps";
pub const ROW: &str = "rowStartedAt";

const CHECK_LIMIT: i64 = 15 * 60;

pub struct Power<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Power<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Power { state_dir }
    }

    pub fn read(&self) -> Result<bool, Failure> {
        Ok(self.kept(KEY)?.is_some_and(|value| value == OFF))
    }

    pub fn is_off(&self) -> bool {
        self.read().unwrap_or(true)
    }

    pub fn off_since(&self) -> Option<i64> {
        self.kept(SINCE)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    pub fn set(&self, on: bool) -> Result<(), Failure> {
        let conn = store::open(&self.state_dir.db()).map_err(usage)?;
        if !on && !self.is_off() {
            keep::Keep::on(&conn).serve_put(SINCE, &clock::now().to_string())?;
        }
        keep::Keep::on(&conn).serve_put(KEY, if on { "on" } else { OFF })
    }

    pub fn checking(&self, now: i64) -> bool {
        self.kept(CHECK)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .is_some_and(|round| runs(&round, now))
    }

    pub fn checks_since(conn: &store::Db) -> Result<Option<i64>, Failure> {
        let Some(text) = keep::Keep::on(conn).serve_get(CHECK)? else {
            return Ok(None);
        };
        let round: Value =
            serde_json::from_str(&text).map_err(|why| usage(format!("{CHECK}: {why}")))?;
        let began = &round[ROW];
        if began.is_null() {
            return Ok(None);
        }
        began
            .as_str()
            .and_then(clock::parse)
            .map(Some)
            .ok_or_else(|| usage(format!("{CHECK}: {ROW} is no time: {began}")))
    }

    fn kept(&self, key: &str) -> Result<Option<String>, Failure> {
        let conn = store::open(&self.state_dir.db()).map_err(usage)?;
        keep::Keep::on(&conn).serve_get(key)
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
#[path = "tests/power.rs"]
mod tests;
