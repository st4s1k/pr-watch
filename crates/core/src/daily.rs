//! The daily step: the logs move to the archive and the days past "Keep logs for N days" go, then the keys whose end
//! state is past the keep days are forgotten and the last screens of sessions that old go. `prw daily` runs it by hand; `prw serve` runs it once a day.
#![allow(clippy::disallowed_methods)] // core owns the outside world

use crate::statedir::StateDir;
use crate::table::Registry;
use crate::wire::{usage, Reply};
use crate::{clock, door, log, store};

impl StateDir {
    pub fn run_daily(&self, registry: &Registry) -> Reply {
        let (now, keep) = (clock::now(), self.settings().keep_logs_days());
        let mut conn = store::open(&self.db()).map_err(usage)?;
        let forgotten = door::prune(&mut conn, registry, now, keep)?;
        let rotated = self
            .rotate_logs(keep, now)
            .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
        let screens = self.prune_last_screens(std::time::SystemTime::now(), keep);
        let line = format!(
        "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten, {screens} last screens deleted",
        rotated.archived, rotated.deleted
    );
        log::action(&line);
        Ok(format!("{line}\n"))
    }
}
