use crate::cmds::files;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

static HELD: Mutex<BTreeMap<PathBuf, File>> = Mutex::new(BTreeMap::new());

pub struct TryLock;

pub struct TryLockGuard(PathBuf);

impl Drop for TryLockGuard {
    fn drop(&mut self) {
        TryLock::free(&self.0);
    }
}

impl TryLock {
    pub fn guard(lock: &Path) -> Option<TryLockGuard> {
        Self::take(lock).then(|| TryLockGuard(lock.to_path_buf()))
    }

    pub fn take(lock: &Path) -> bool {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        if held.contains_key(lock) {
            return false;
        }
        let _ = lock.parent().map(fs::create_dir_all);
        let Ok(file) = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(Self::os_lock(lock))
        else {
            return false;
        };
        if file.try_lock().is_err() || Self::held_by_other(lock) {
            return false;
        }
        if fs::create_dir_all(lock)
            .and_then(|()| fs::write(lock.join("pid"), std::process::id().to_string()))
            .is_err()
        {
            return false;
        }
        held.insert(lock.to_path_buf(), file);
        true
    }

    pub fn free(lock: &Path) {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        if fs::read_to_string(lock.join("pid"))
            .is_ok_and(|pid| pid.trim() == std::process::id().to_string())
        {
            let _ = fs::remove_dir_all(lock);
        }
        held.remove(lock);
    }

    pub fn dead(lock: &Path) -> bool {
        Self::holder(lock).is_some_and(|p| !files::alive(p))
    }

    fn held_by_other(lock: &Path) -> bool {
        Self::holder(lock)
            .is_some_and(|p| p.cast_unsigned() != std::process::id() && files::alive(p))
    }

    fn holder(lock: &Path) -> Option<i32> {
        fs::read_to_string(lock.join("pid"))
            .ok()?
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|p| *p > 0)
    }

    fn os_lock(lock: &Path) -> PathBuf {
        let mut name = lock.as_os_str().to_owned();
        name.push(".flock");
        PathBuf::from(name)
    }
}
