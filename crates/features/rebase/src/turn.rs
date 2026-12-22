use prw_core::filelock::FileLock;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::rebase::By;

pub(crate) const TAKEN: &str = "another rebase runs";

pub struct Turn {
    held: FileLock,
}

impl Turn {
    pub fn take(state_dir: &StateDir, key: &str, by: By) -> Result<Option<Turn>, Failure> {
        std::fs::create_dir_all(state_dir).map_err(|why| usage(why.to_string()))?;
        let path = state_dir.rebase_lock();
        let held = match by {
            By::Press | By::Job => FileLock::wait(&path).map(Some),
            By::Check | By::EarlierPress => FileLock::try_take(&path),
        };
        let held = held.map_err(|why| usage(format!("rebase: {why}")))?;
        Ok(held.map(|mut held| {
            held.name_owner(key);
            Turn { held }
        }))
    }

    pub fn at_rest(state_dir: &StateDir, key: &str, look: impl FnOnce() -> bool) -> bool {
        let path = state_dir.rebase_lock();
        let another = || {
            let owner = FileLock::owner(&path);
            !owner.is_empty() && owner != key
        };
        match FileLock::try_take(&path) {
            Ok(Some(_held)) => look(),
            Ok(None) => another() && look() && another(),
            Err(_) => false,
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.held.name_owner("");
    }
}
