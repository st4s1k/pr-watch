use std::collections::HashSet;

use crate::door;
use crate::keep::Keep;
use crate::ondemand::OnDemand;
use crate::registry::Registry;
use crate::store::{self, Db, SqlResult};
use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::rotation::{Rotated, Rotation};
use prw_core::session::jobs::JobFolders;
use prw_core::session::last::LastScreens;
use prw_core::spanday::SpanDay;
use prw_types::clock;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;
use serde_json::Value;

const SPANS_DAY: &str = "spans-day";

pub struct Daily<'a> {
    state: &'a StateDir,
}

impl<'a> Daily<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn run(&self, registry: &Registry) -> Reply {
        let (now, keep) = (clock::now(), Settings::of(self.state).keep_logs_days());
        let mut conn = store::open(&self.state.db()).map_err(usage)?;
        let forgotten = door::Kept::prune(&mut conn, registry, now, keep)?;
        let rotated = Rotation::new(self.state, keep, now).run();
        Self::keep_spans(&conn, &rotated);
        let (at, screens) = (std::time::SystemTime::now(), LastScreens::new(self.state));
        let screens = screens.prune(at, keep);
        let running = Self::running_sessions(&conn)
            .map_err(|why| usage(format!("the sessions cannot be read: {why}")))?;
        let jobs = JobFolders::new(self.state).prune(at, keep, &running);
        let clones = OnDemand::of(self.state).drop_unread(keep).len();
        let line = format!(
            "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten, {screens} last screens deleted, {jobs} job folders deleted, {clones} unread repo clones dropped",
            rotated.archived, rotated.deleted
        );
        rotated.reply(&line)
    }

    pub fn keep_spans(conn: &Db, rotated: &Rotated) {
        if let Some(day) = rotated
            .spans
            .as_ref()
            .filter(|day| Self::is_no_older(conn, day))
        {
            if let Ok(json) = serde_json::to_string(day) {
                Keep::on(conn)
                    .serve_put(SPANS_DAY, &json)
                    .or_log("spans day");
            }
        }
    }

    fn is_no_older(conn: &Db, spans: &SpanDay) -> bool {
        let kept: Option<Value> = serde_json::from_str(&Self::kept_spans(conn)).ok();
        let kept_day = kept.as_ref().and_then(|kept| kept["day"].as_str());
        kept_day <= spans.day.as_deref()
    }

    pub fn kept_spans(conn: &Db) -> String {
        Keep::on(conn)
            .serve_get(SPANS_DAY)
            .ok()
            .flatten()
            .unwrap_or_else(|| {
                serde_json::to_string(&SpanDay::default()).unwrap_or_else(|_| "{}".into())
            })
    }

    fn running_sessions(conn: &Db) -> SqlResult<HashSet<String>> {
        let ids = conn.rx().query_map(
            "SELECT id FROM sessions WHERE state != 'ended'",
            [],
            |row| row.get(0),
        )?;
        Ok(ids.into_iter().collect())
    }
}

#[cfg(test)]
#[path = "tests/daily.rs"]
mod tests;
