use std::fs::{self, Metadata};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::Value;

const SETTLE: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum ConfigReadError {
    #[error("config.json cannot be read: {0}")]
    Io(#[source] io::Error),
    #[error("config.json is not a JSON object")]
    NotObject,
    #[error("config.json does not parse: line {}: {}", .0.line(), .0)]
    Parse(#[source] serde_json::Error),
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
        let bytes = fs::read(&file).map_err(ConfigReadError::Io)?;
        let value = Arc::new(Self::parsed(&bytes)?);
        if Self::settled(marks.modified, now) {
            Self::store(state, marks, Arc::clone(&value));
        }
        Ok(value)
    }

    pub fn read_if_there(state: &StateDir) -> Result<Option<Arc<Value>>, ConfigReadError> {
        match Self::read(state) {
            Ok(good) => Ok(Some(good)),
            Err(ConfigReadError::Io(why)) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(why),
        }
    }

    pub fn parsed(bytes: &[u8]) -> Result<Value, ConfigReadError> {
        match serde_json::from_slice::<Value>(bytes) {
            Ok(value) if value.is_object() => Ok(value),
            Ok(_) => Err(ConfigReadError::NotObject),
            Err(why) => Err(ConfigReadError::Parse(why)),
        }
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
