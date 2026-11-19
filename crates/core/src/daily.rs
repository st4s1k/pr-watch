//! The daily step: the logs move to the archive and the days past "Keep logs for N days" go, then the keys whose end
//! state is past the keep days are forgotten, and the last screens and job folders of sessions that old go. `prw daily` runs it by hand; `prw serve` runs it once a day.
#![allow(clippy::disallowed_methods)] // core owns the outside world

use std::collections::HashSet;

use crate::config::Settings;
use crate::log::Logs;
use crate::session::jobs::JobFolders;
use crate::session::last::LastScreens;
use crate::statedir::StateDir;
use crate::table::Registry;
use crate::wire::{usage, Reply};
use crate::{clock, door, log, store};

/// The daily step of one state folder.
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
        let rotated = Logs::new(self.state)
            .rotate(keep, now)
            .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
        let (at, screens) = (std::time::SystemTime::now(), LastScreens::new(self.state));
        let screens = screens.prune(at, keep);
        let running = self
            .running_sessions(&conn)
            .map_err(|why| usage(format!("the sessions cannot be read: {why}")))?;
        let jobs = JobFolders::new(self.state).prune(at, keep, &running);
        let line = format!(
            "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten, {screens} last screens deleted, {jobs} job folders deleted",
            rotated.archived, rotated.deleted
        );
        log::action(&line);
        Ok(format!("{line}\n"))
    }

    /// The ids of the sessions that have not ended: their job folders stay.
    fn running_sessions(
        &self,
        conn: &store::Connection,
    ) -> Result<HashSet<String>, rusqlite::Error> {
        let mut query = conn.prepare("SELECT id FROM sessions WHERE state != 'ended'")?;
        let ids = query.query_map([], |row| row.get(0))?;
        ids.collect()
    }
}

#[cfg(test)]
#[path = "tests/daily.rs"]
mod tests;
