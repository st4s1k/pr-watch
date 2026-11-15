//! One rebase at a time on this Mac: the watcher's rebases and a Rebase now press take this turn, so two `git rebase`
//! never run side by side. The watcher does not wait for it (the next check tries again); a press does.
use std::fs::{File, OpenOptions, TryLockError};

use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};

use crate::rebase::By;

/// The turn, held until it is dropped; the system drops it with the process.
pub struct Turn {
    _held: File,
}

impl Turn {
    /// The turn for a rebase by `by`: None when the watcher finds another rebase running.
    pub fn take(state_dir: &StateDir, by: By) -> Result<Option<Turn>, Failure> {
        std::fs::create_dir_all(state_dir).map_err(|why| usage(why.to_string()))?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(state_dir.rebase_lock())
            .map_err(|why| usage(format!("rebase: no lock file: {why}")))?;
        match by {
            By::Press => file
                .lock()
                .map_err(|why| usage(format!("rebase: lock: {why}")))?,
            By::Check => match file.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(why)) => return Err(usage(format!("rebase: lock: {why}"))),
            },
        }
        Ok(Some(Turn { _held: file }))
    }
}
