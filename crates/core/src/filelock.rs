use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Seek, Write};
use std::path::Path;

use crate::filelockerror::FileLockError;

pub struct FileLock {
    held: File,
}

impl FileLock {
    pub fn wait(path: &Path) -> Result<FileLock, FileLockError> {
        let file = Self::file(path)?;
        file.lock().map_err(FileLockError::NotLocked)?;
        Ok(FileLock { held: file })
    }

    pub fn try_take(path: &Path) -> Result<Option<FileLock>, FileLockError> {
        let file = Self::file(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(FileLock { held: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(why)) => Err(FileLockError::NotLocked(why)),
        }
    }

    pub fn name_owner(&mut self, owner: &str) {
        let _ = self
            .held
            .set_len(0)
            .and_then(|()| self.held.rewind())
            .and_then(|()| self.held.write_all(owner.as_bytes()));
    }

    pub fn owner(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    fn file(path: &Path) -> Result<File, FileLockError> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(FileLockError::NotOpened)
    }
}
