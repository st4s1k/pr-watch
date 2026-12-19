use std::fs;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prw_types::statedir::StateDir;

use crate::filelock::FileLock;

static LOCK: Mutex<()> = Mutex::new(());

pub struct ConfigLock {
    _thread: MutexGuard<'static, ()>,
    _file: FileLock,
}

impl ConfigLock {
    pub fn acquire(state: &StateDir) -> std::io::Result<ConfigLock> {
        let thread = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(state)?;
        let path = state.config().with_extension("json.lock");
        let file = FileLock::wait(&path).map_err(|why| std::io::Error::other(why.to_string()))?;
        Ok(ConfigLock {
            _thread: thread,
            _file: file,
        })
    }
}
