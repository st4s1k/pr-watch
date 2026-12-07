use prw_types::statedir::StateDir;
use std::fs::{self, File, OpenOptions, TryLockError};

const FILE: &str = ".update.lock";

pub struct Lock(File);

impl Lock {
    pub fn take(state_dir: &StateDir) -> Option<Lock> {
        let _ = fs::create_dir_all(state_dir);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(state_dir.join(FILE))
            .ok()?;
        file.try_lock().ok().map(|()| Lock(file))
    }

    pub fn held(state_dir: &StateDir) -> bool {
        let path = state_dir.join(FILE);
        let Ok(file) = OpenOptions::new().write(true).open(&path) else {
            return false;
        };
        if let Err(err) = file.try_lock() {
            return matches!(err, TryLockError::WouldBlock);
        }
        let _ = file.unlock();
        false
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
#[path = "tests/lock.rs"]
mod tests;
