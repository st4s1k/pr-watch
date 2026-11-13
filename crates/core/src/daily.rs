//! The daily step: the logs move to the archive and the days past "Keep logs for N days" go, then the keys whose end
//! state is past the keep days are forgotten and the last screens of sessions that old go. `prw daily` runs it by hand; `prw serve` runs it once a day.
#![allow(clippy::disallowed_methods)] // core owns the outside world

use crate::config::Settings;
use crate::log::Logs;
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
        let forgotten = door::prune(&mut conn, registry, now, keep)?;
        let rotated = Logs::new(self.state)
            .rotate(keep, now)
            .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
        let screens = LastScreens::new(self.state).prune(std::time::SystemTime::now(), keep);
        let line = format!(
        "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten, {screens} last screens deleted",
        rotated.archived, rotated.deleted
    );
        log::action(&line);
        Ok(format!("{line}\n"))
    }
}
