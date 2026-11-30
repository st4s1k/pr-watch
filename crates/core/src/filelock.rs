use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

use crate::filelockerror::FileLockError;

pub struct FileLock {
    _held: File,
}

impl FileLock {
    pub fn wait(path: &Path) -> Result<FileLock, FileLockError> {
        let file = Self::file(path)?;
        file.lock().map_err(FileLockError::NotLocked)?;
        Ok(FileLock { _held: file })
    }

    pub fn try_take(path: &Path) -> Result<Option<FileLock>, FileLockError> {
        let file = Self::file(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(FileLock { _held: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(why)) => Err(FileLockError::NotLocked(why)),
        }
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
