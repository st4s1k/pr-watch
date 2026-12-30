use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::filelockerror::FileLockError;
use crate::log::OrLog;
use crate::safefile::SafeFile;

pub struct FileLock {
    _held: File,
    path: PathBuf,
}

impl FileLock {
    pub fn wait(path: &Path) -> Result<FileLock, FileLockError> {
        let file = Self::file(path)?;
        file.lock().map_err(FileLockError::NotLocked)?;
        Ok(FileLock {
            _held: file,
            path: path.to_path_buf(),
        })
    }

    pub fn try_take(path: &Path) -> Result<Option<FileLock>, FileLockError> {
        let file = Self::file(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(FileLock {
                _held: file,
                path: path.to_path_buf(),
            })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(why)) => Err(FileLockError::NotLocked(why)),
        }
    }

    pub fn name_owner(&mut self, owner: &str) {
        let path = Self::owner_path(&self.path);
        if owner.is_empty() {
            if let Err(why) = std::fs::remove_file(&path) {
                if why.kind() != std::io::ErrorKind::NotFound {
                    Err::<(), _>(why).or_log("lock owner");
                }
            }
        } else {
            SafeFile::write(&path, owner.as_bytes()).or_log("lock owner");
        }
    }

    pub fn owner(path: &Path) -> String {
        std::fs::read_to_string(Self::owner_path(path)).unwrap_or_default()
    }

    fn owner_path(path: &Path) -> PathBuf {
        let mut name = path.as_os_str().to_os_string();
        name.push(".owner");
        PathBuf::from(name)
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

#[cfg(test)]
#[path = "tests/filelock.rs"]
mod tests;
