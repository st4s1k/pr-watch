//! Shut down and Power on. Shut down is kept in pr-watch.db, so it holds after a restart until Power on.
use std::path::Path;

use prw_core::wire::{usage, Failure};
use prw_core::{keep, paths, store};

const KEY: &str = "power";
const OFF: &str = "off";

/// True when the person shut PR Watch down.
pub fn is_off(state_dir: &Path) -> bool {
    store::open(&paths::db(state_dir))
        .ok()
        .and_then(|conn| keep::serve_get(&conn, KEY).ok().flatten())
        .is_some_and(|value| value == OFF)
}

/// Keep the power: `on` false is Shut down.
pub fn set(state_dir: &Path, on: bool) -> Result<(), Failure> {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    keep::serve_put(&mut conn, KEY, if on { "on" } else { OFF })
}
