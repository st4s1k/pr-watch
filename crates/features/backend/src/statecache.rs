use std::collections::HashMap;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use prw_cards::PageState;
use prw_settings::file::ConfigFile;
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::dataversion::DataVersion;
use crate::flight::Flight;

#[derive(Clone, PartialEq, Eq)]
struct StateMark {
    data_version: i64,
    config_stamp: String,
}

struct CachedEntry {
    watcher: DataVersion,
    mark: Option<StateMark>,
    value: Option<Arc<PageState>>,
    building: Option<(StateMark, Arc<Flight>)>,
}

enum Asked {
    Kept(Arc<PageState>),
    Wait(Arc<Flight>),
    Build(StateMark, Arc<Flight>),
}

pub struct StateCache;

impl StateCache {
    fn table() -> &'static Mutex<HashMap<PathBuf, CachedEntry>> {
        static CACHE: OnceLock<Mutex<HashMap<PathBuf, CachedEntry>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn db_path(conn: &Db) -> Option<PathBuf> {
        conn.path()
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    }

    fn ask(path: &PathBuf, state_dir: &StateDir) -> Option<Asked> {
        let config_stamp = ConfigFile::of(state_dir).stamp();
        let mut table = Self::table()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = if let Some(entry) = table.get_mut(path) {
            entry
        } else {
            let watcher = DataVersion::open(path).ok()?;
            table.entry(path.clone()).or_insert(CachedEntry {
                watcher,
                mark: None,
                value: None,
                building: None,
            })
        };
        let mark = StateMark {
            data_version: entry.watcher.now(),
            config_stamp,
        };
        if let Some(value) = entry
            .value
            .as_ref()
            .filter(|_| entry.mark.as_ref() == Some(&mark))
        {
            return Some(Asked::Kept(Arc::clone(value)));
        }
        if let Some((_, flight)) = entry.building.as_ref().filter(|(built, _)| *built == mark) {
            return Some(Asked::Wait(Arc::clone(flight)));
        }
        let flight = Arc::new(Flight::default());
        entry.building = Some((mark.clone(), Arc::clone(&flight)));
        Some(Asked::Build(mark, flight))
    }

    fn land(path: &PathBuf, mark: StateMark, flight: &Arc<Flight>, value: Option<Arc<PageState>>) {
        {
            let mut table = Self::table()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(entry) = table.get_mut(path) {
                if entry
                    .building
                    .as_ref()
                    .is_some_and(|(_, building)| Arc::ptr_eq(building, flight))
                {
                    entry.building = None;
                }
                if let Some(value) = value
                    .as_ref()
                    .filter(|_| entry.watcher.now() == mark.data_version)
                {
                    entry.mark = Some(mark);
                    entry.value = Some(Arc::clone(value));
                }
            }
        }
        flight.land(value);
    }

    pub fn get_or_build<E>(
        state_dir: &StateDir,
        conn: &Db,
        build: impl FnOnce() -> Result<PageState, E>,
    ) -> Result<PageState, E> {
        let Some(path) = Self::db_path(conn) else {
            return build();
        };
        match Self::ask(&path, state_dir) {
            None => build(),
            Some(Asked::Kept(value)) => Ok(Arc::unwrap_or_clone(value)),
            Some(Asked::Wait(flight)) => match flight.wait() {
                Some(value) => Ok(Arc::unwrap_or_clone(value)),
                None => build(),
            },
            Some(Asked::Build(mark, flight)) => {
                let built = catch_unwind(AssertUnwindSafe(build));
                let value = match &built {
                    Ok(Ok(value)) => Some(Arc::new(value.clone())),
                    _ => None,
                };
                Self::land(&path, mark, &flight, value);
                built.unwrap_or_else(|panic| resume_unwind(panic))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/statecache.rs"]
mod tests;
