//! Shut down and Power on. Shut down is kept in pr-watch.db, so it holds after a restart until Power on.
use std::path::Path;

use crate::wire::{usage, Failure};
use crate::{clock, keep, paths, store};

const KEY: &str = "power";
const SINCE: &str = "power-since";
const OFF: &str = "off";

/// True when the person shut PR Watch down.
pub fn is_off(state_dir: &Path) -> bool {
    store::open(&paths::db(state_dir))
        .ok()
        .and_then(|conn| keep::serve_get(&conn, KEY).ok().flatten())
        .is_some_and(|value| value == OFF)
}

/// Since when PR Watch is shut down; None when it is on, or when it was shut down before the time was kept.
pub fn off_since(state_dir: &Path) -> Option<i64> {
    let conn = store::open(&paths::db(state_dir)).ok()?;
    keep::serve_get(&conn, SINCE)
        .ok()
        .flatten()
        .and_then(|text| text.parse().ok())
}

/// Keep the power: `on` false is Shut down, and when.
pub fn set(state_dir: &Path, on: bool) -> Result<(), Failure> {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    if !on && !is_off(state_dir) {
        keep::serve_put(&mut conn, SINCE, &clock::now().to_string())?;
    }
    keep::serve_put(&mut conn, KEY, if on { "on" } else { OFF })
}
