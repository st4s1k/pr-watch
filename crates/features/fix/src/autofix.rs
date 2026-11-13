//! When Auto-fix starts the fix session: the PR's switch and the global one are on, and the PR has been in Fixing for
//! 10 minutes, the time your own session has to take it.
use prw_core::config::Settings;
use prw_core::door::{self, Kept};
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::engine::PR;
use prw_pr::pr::Pr;

use crate::claim;

/// Seconds a PR waits in Fixing before the fix session takes the job.
pub const WAIT: i64 = 10 * 60;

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

    /// The wait of `key` while a fix session may be coming: the PR is in Fixing and nobody claimed it.
    pub fn coming(conn: &Connection, key: &str) -> Option<Self> {
        let kept = door::read(conn, PR, key)
            .ok()?
            .filter(|kept| Pr::parse(&kept.state) == Some(Pr::Fixing))?;
        if claim::held(conn, key).ok()?.is_some() {
            return None;
        }
        Self::of(conn, &kept, key).ok()
    }

    /// True once the PR has waited its 10 minutes at `now`.
    pub fn over(&self, now: i64) -> bool {
        now - self.since >= WAIT
    }

    /// When the fix session takes the PR; None once the wait is over at `now`.
    pub fn starts_at(&self, now: i64) -> Option<i64> {
        (!self.over(now)).then_some(self.since + WAIT)
    }
}

/// Auto-fix on for `key`: the global switch and the card's own, which is off until its owner flips it.
pub fn on(conn: &Connection, state_dir: &StateDir, key: &str) -> Result<bool, Failure> {
    prw_pr::autofix::on(conn, Settings::of(state_dir).auto_fix(), key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fix_session_waits_ten_minutes() {
        let wait = Wait { since: 1_000 };
        assert!(!wait.over(1_000 + 9 * 60 + 59));
        assert!(wait.over(1_000 + 10 * 60));
        assert!(wait.over(1_000 + 3 * 3600));
        assert_eq!(wait.starts_at(1_000 + 9 * 60 + 59), Some(1_000 + WAIT));
        assert_eq!(wait.starts_at(1_000 + WAIT), None);
    }
}
