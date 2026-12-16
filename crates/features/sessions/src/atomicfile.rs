use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use prw_core::filelock::FileLock;
use prw_types::statedir::StateDir;

static LIST_LOCK: Mutex<()> = Mutex::new(());
static SEEN_LOCK: Mutex<()> = Mutex::new(());
static LEARNED_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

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

    fn temp_path(path: &Path) -> PathBuf {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_name = format!(".{name}.tmp.{}.{seq}", std::process::id());
        match path.parent() {
            Some(parent) => parent.join(temp_name),
            None => PathBuf::from(temp_name),
        }
    }

    pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = Self::temp_path(path);
        if let Err(why) = std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, path)) {
            let _ = std::fs::remove_file(&temp);
            return Err(why);
        }
        Ok(())
    }

    pub fn remove_if_exists(path: &Path) -> std::io::Result<()> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(why) => Err(why),
        }
    }
}
