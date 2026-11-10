//! The daily step: the logs move to the archive and the days past "Keep logs for N days" go, then the keys whose end
//! state is past the keep days are forgotten and the last screens of sessions that old go. `prw daily` runs it by hand; `prw serve` runs it once a day.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::path::Path;

use crate::table::Registry;
use crate::wire::{usage, Reply};
use crate::{clock, door, log, paths, session, settings, store};

pub fn run(state_dir: &Path, registry: &Registry) -> Reply {
    let (now, keep) = (clock::now(), settings::keep_logs_days(state_dir));
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let forgotten = door::prune(&mut conn, registry, now, keep)?;
    let rotated = log::rotate(state_dir, keep, now)
        .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
    let screens = session::last::prune(state_dir, std::time::SystemTime::now(), keep);
    let line = format!(
        "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten, {screens} last screens deleted",
        rotated.archived, rotated.deleted
    );
    log::action(&line);
    Ok(format!("{line}\n"))
}
