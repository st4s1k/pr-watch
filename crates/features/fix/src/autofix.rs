use prw_core::config::Settings;
use prw_pr::engine::PR;
use prw_store::door::Kept;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

pub struct Wait {
    pub since: i64,
}

impl Wait {
    pub fn of(conn: &Connection, kept: &Kept, key: &str) -> Result<Self, Failure> {
        let since = kept.held_since(conn, PR, key, "behind_main")?;
        Ok(Self { since })
    }

    pub fn on(conn: &Connection, state_dir: &StateDir, key: &str) -> Result<bool, Failure> {
        prw_pr::autofix::FixOwner::of(conn, Settings::of(state_dir).auto_fix()).on(key)
    }
}
