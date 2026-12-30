use std::sync::{Mutex, MutexGuard, PoisonError};

use prw_types::statedir::StateDir;

use crate::filelock::FileLock;
use crate::safefile::SafeFile;

static LOCK: Mutex<()> = Mutex::new(());

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static BEFORE_ACQUIRE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        std::cell::RefCell::new(None);
}

pub struct ConfigLock {
    _thread: MutexGuard<'static, ()>,
    _file: FileLock,
}

impl ConfigLock {
    #[cfg(any(test, feature = "mocks"))]
    pub fn on_next_acquire(hook: impl FnOnce() + 'static) {
        BEFORE_ACQUIRE.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
    }

    pub fn acquire(state: &StateDir) -> std::io::Result<ConfigLock> {
        #[cfg(any(test, feature = "mocks"))]
        if let Some(hook) = BEFORE_ACQUIRE.with(|slot| slot.borrow_mut().take()) {
            hook();
        }
        let thread = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        SafeFile::create_private_dir(state)?;
        let path = state.config_lock();
        let file = FileLock::wait(&path).map_err(|why| std::io::Error::other(why.to_string()))?;
        Ok(ConfigLock {
            _thread: thread,
            _file: file,
        })
    }
}
