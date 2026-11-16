//! When Auto-fix starts the fix session: the PR's switch and the global one are on. `Wait::of` is the start of the
//! stay in Fixing, which the take reads.
use prw_core::config::Settings;
use prw_core::door::Kept;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::engine::PR;

/// The wait of one PR in Fixing: when its stay began, as the wait counts it.
pub struct Wait {
    pub since: i64,
}

impl Wait {
    /// The wait of `key`, kept in Fixing: a trip out to "behind main" and back is no break.
    pub fn of(conn: &Connection, kept: &Kept, key: &str) -> Result<Self, Failure> {
        let since = kept.held_since(conn, PR, key, "behind_main")?;
        Ok(Self { since })
    }

    /// Auto-fix on for `key`: the global switch and the card's own, which is off until its owner flips it.
    pub fn on(conn: &Connection, state_dir: &StateDir, key: &str) -> Result<bool, Failure> {
        prw_pr::autofix::FixOwner::of(conn, Settings::of(state_dir).auto_fix()).on(key)
    }
}
