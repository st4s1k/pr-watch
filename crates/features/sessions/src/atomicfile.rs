use std::path::Path;
use std::sync::Mutex;

use prw_core::filelock::FileLock;
use prw_core::safefile::SafeFile;
use prw_types::statedir::StateDir;

static LIST_LOCK: Mutex<()> = Mutex::new(());
static SEEN_LOCK: Mutex<()> = Mutex::new(());
static LEARNED_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
pub enum LockScope {
    List,
    Seen,
    Learned,
}

impl LockScope {
    fn mutex(self) -> &'static Mutex<()> {
        match self {
            LockScope::List => &LIST_LOCK,
            LockScope::Seen => &SEEN_LOCK,
            LockScope::Learned => &LEARNED_LOCK,
        }
    }

    fn file_name(self) -> &'static str {
        match self {
            LockScope::List => ".list.lock",
            LockScope::Seen => ".seen.lock",
            LockScope::Learned => ".learned.lock",
        }
    }
}

pub struct AtomicFile;

impl AtomicFile {
    fn lock_file(state_dir: &StateDir, scope: LockScope) -> std::io::Result<FileLock> {
        let folder = state_dir.join("instructions");
        std::fs::create_dir_all(&folder)?;
        FileLock::wait(&folder.join(scope.file_name()))
            .map_err(|why| std::io::Error::other(why.to_string()))
    }

    pub fn lock_and_run<T, E>(
        state_dir: &StateDir,
        scope: LockScope,
        on_lock: impl FnOnce(std::io::Error) -> E,
        work: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let _guard = scope
            .mutex()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _file_lock = Self::lock_file(state_dir, scope).map_err(on_lock)?;
        work()
    }

    pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        SafeFile::write(path, bytes)
    }

    pub fn remove_if_exists(path: &Path) -> std::io::Result<()> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(why) => Err(why),
        }
    }
}

#[cfg(test)]
#[path = "tests/atomicfile.rs"]
mod tests;
