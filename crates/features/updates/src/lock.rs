use prw_core::log;
use prw_types::statedir::StateDir;
use std::fs::{self, File, OpenOptions, TryLockError};

const FILE: &str = ".update.lock";

pub struct Lock(File);

impl Lock {
    fn unlock_file(file: &File) {
        if let Err(why) = file.unlock() {
            log::action(&format!("unlocking {FILE}: {why}"));
        }
    }

    pub fn take(state_dir: &StateDir) -> Option<Lock> {
        if let Err(why) = fs::create_dir_all(state_dir) {
            log::action(&format!(
                "creating update lock directory {}: {why}",
                state_dir.display()
            ));
        }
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
        Self::unlock_file(&file);
        false
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        Self::unlock_file(&self.0);
    }
}

#[cfg(test)]
#[path = "tests/lock.rs"]
mod tests;
