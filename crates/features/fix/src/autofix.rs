//! When Auto-fix starts the fix session: the PR's switch and the global one are on, and the PR has been in Fixing for
//! 10 minutes, the time your own session has to take it.
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_core::{keep, settings};
use std::path::Path;

/// Seconds a PR waits in Fixing before the fix session takes the job.
pub const WAIT: i64 = 10 * 60;

/// The switch of each card (`auto_fix`).
pub const SWITCH: &str = "auto_fix";

/// True once a PR in Fixing since `since` has waited its 10 minutes at `now`.
pub fn waited(since: i64, now: i64) -> bool {
    now - since >= WAIT
}

/// The global Auto-fix switch (`auto_fix.on`, on unless the settings say off).
pub fn global(state_dir: &Path) -> bool {
    settings::setting(state_dir, SWITCH)["on"]
        .as_bool()
        .unwrap_or(true)
}

/// Auto-fix on for `key`: the global switch and the card's own, which is off until its owner flips it.
pub fn on(conn: &Connection, state_dir: &Path, key: &str) -> Result<bool, Failure> {
    Ok(global(state_dir) && keep::switch(conn, key, SWITCH)?.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fix_session_waits_ten_minutes() {
        assert!(!waited(1_000, 1_000 + 9 * 60 + 59));
        assert!(waited(1_000, 1_000 + 10 * 60));
        assert!(waited(1_000, 1_000 + 3 * 3600));
    }
}
