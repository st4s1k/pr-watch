use std::collections::HashSet;

use crate::{door, store};
use prw_core::config::Settings;
use prw_core::log;
use prw_core::log::Logs;
use prw_core::session::jobs::JobFolders;
use prw_core::session::last::LastScreens;
use prw_core::table::Registry;
use prw_types::clock;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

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
        let running = Self::running_sessions(&conn)
            .map_err(|why| usage(format!("the sessions cannot be read: {why}")))?;
        let jobs = JobFolders::new(self.state).prune(at, keep, &running);
        let line = format!(
            "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten, {screens} last screens deleted, {jobs} job folders deleted",
            rotated.archived, rotated.deleted
        );
        log::action(&line);
        Ok(format!("{line}\n"))
    }

    fn running_sessions(conn: &store::Connection) -> Result<HashSet<String>, rusqlite::Error> {
        let mut query = conn.prepare("SELECT id FROM sessions WHERE state != 'ended'")?;
        let ids = query.query_map([], |row| row.get(0))?;
        ids.collect()
    }
}

#[cfg(test)]
#[path = "tests/daily.rs"]
mod tests;
