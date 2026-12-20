use std::fs::{self, Metadata};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::Value;

const SETTLE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub enum ConfigReadError {
    Io(io::Error),
    Parse(serde_json::Error),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Marks {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    dev: u64,
    #[cfg(unix)]
    ino: u64,
    #[cfg(unix)]
    ctime: i64,
    #[cfg(unix)]
    ctime_nsec: i64,
}

impl Marks {
    fn from_meta(meta: &Metadata) -> io::Result<Marks> {
        let modified = meta.modified()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            Ok(Marks {
                len: meta.len(),
                modified,
                dev: meta.dev(),
                ino: meta.ino(),
                ctime: meta.ctime(),
                ctime_nsec: meta.ctime_nsec(),
            })
        }
        #[cfg(not(unix))]
        {
            Ok(Marks {
                len: meta.len(),
                modified,
            })
        }
    }
}

struct KeptEntry {
    state: StateDir,
    marks: Marks,
    value: Arc<Value>,
}

static KEPT: Mutex<Vec<KeptEntry>> = Mutex::new(Vec::new());

#[cfg(any(test, feature = "mocks"))]
static STATS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub struct ConfigKept;

impl ConfigKept {
    #[cfg(any(test, feature = "mocks"))]
    pub fn stats() -> u64 {
        STATS.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn read(state: &StateDir) -> Result<Arc<Value>, ConfigReadError> {
        let file = state.config();
        let now = SystemTime::now();
        #[cfg(any(test, feature = "mocks"))]
        STATS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let meta = fs::metadata(&file).map_err(ConfigReadError::Io)?;
        let marks = Marks::from_meta(&meta).map_err(ConfigReadError::Io)?;
        if let Some(value) = Self::kept(state, &marks) {
            return Ok(value);
        }
        Loads::note(Load::Config);
        let text = fs::read_to_string(&file).map_err(ConfigReadError::Io)?;
        let value = Arc::new(serde_json::from_str::<Value>(&text).map_err(ConfigReadError::Parse)?);
        if Self::settled(marks.modified, now) {
            Self::store(state, marks, Arc::clone(&value));
        }
        Ok(value)
    }

    pub(crate) fn settled(modified: SystemTime, now: SystemTime) -> bool {
        now.duration_since(modified).is_ok_and(|age| age >= SETTLE)
    }

    fn kept(state: &StateDir, marks: &Marks) -> Option<Arc<Value>> {
        KEPT.lock().ok()?.iter().find_map(|entry| {
            (&entry.state == state && &entry.marks == marks).then(|| Arc::clone(&entry.value))
        })
    }

    fn store(state: &StateDir, marks: Marks, value: Arc<Value>) {
        let Ok(mut kept) = KEPT.lock() else {
            return;
        };
        kept.retain(|entry| &entry.state != state);
        kept.push(KeptEntry {
            state: state.clone(),
            marks,
            value,
        });
    }
}

#[cfg(test)]
#[path = "tests/configkept.rs"]
mod tests;
