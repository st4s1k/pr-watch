//! The update's lock: one update at a time. A file in the state folder made with `create_new`; one older than half an
//! hour is what an update that died left, and is taken over.
use prw_core::statedir::StateDir;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const FILE: &str = ".update.lock";
const STALE: Duration = Duration::from_secs(30 * 60);

pub struct Lock(PathBuf);

impl Lock {
    fn fresh(file: &Path) -> bool {
        fs::metadata(file)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age < STALE)
    }

    /// The lock, or None while another update holds it.
    pub fn take(state_dir: &StateDir) -> Option<Lock> {
        let file = state_dir.join(FILE);
        let _ = fs::create_dir_all(state_dir);
        if file.exists() && !Lock::fresh(&file) {
            let _ = fs::remove_file(&file);
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .ok()?;
        Some(Lock(file))
    }

    /// True while an update runs.
    pub fn held(state_dir: &StateDir) -> bool {
        let file = state_dir.join(FILE);
        file.exists() && Lock::fresh(&file)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
