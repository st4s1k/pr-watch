use std::fs::{File, OpenOptions, TryLockError};

use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};

use crate::rebase::By;

pub struct Turn {
    _held: File,
}

impl Turn {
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
