use prw_core::filelock::FileLock;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::rebase::By;

pub struct Turn {
    _held: FileLock,
}

impl Turn {
    pub fn take(state_dir: &StateDir, by: By) -> Result<Option<Turn>, Failure> {
        std::fs::create_dir_all(state_dir).map_err(|why| usage(why.to_string()))?;
        let path = state_dir.rebase_lock();
        let held = match by {
            By::Press => FileLock::wait(&path).map(Some),
            By::Check => FileLock::try_take(&path),
        };
        let held = held.map_err(|why| usage(format!("rebase: {why}")))?;
        Ok(held.map(|lock| Turn { _held: lock }))
    }
}
