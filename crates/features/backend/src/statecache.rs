use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use prw_settings::file::ConfigFile;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::dataversion::DataVersion;

#[derive(Clone, PartialEq, Eq)]
struct StateMark {
    data_version: i64,
    config_stamp: String,
}

struct CachedEntry {
    watcher: DataVersion,
    mark: Option<StateMark>,
    value: Option<Value>,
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

    fn current_mark(path: &PathBuf, state_dir: &StateDir) -> Option<(StateMark, Option<Value>)> {
        let config_stamp = ConfigFile::of(state_dir).stamp();
        let mut table = Self::table()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = if let Some(entry) = table.get_mut(path) {
            entry
        } else {
            let watcher = DataVersion::open(path)?;
            table.entry(path.clone()).or_insert(CachedEntry {
                watcher,
                mark: None,
                value: None,
            })
        };
        let mark = StateMark {
            data_version: entry.watcher.now(),
            config_stamp,
        };
        let hit = if entry.mark.as_ref() == Some(&mark) {
            entry.value.clone()
        } else {
            None
        };
        Some((mark, hit))
    }

    fn store(path: &PathBuf, mark: StateMark, value: Value) {
        let mut table = Self::table()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(entry) = table.get_mut(path) else {
            return;
        };
        if entry.watcher.now() == mark.data_version {
            entry.mark = Some(mark);
            entry.value = Some(value);
        }
    }

    pub fn get_or_build<E>(
        state_dir: &StateDir,
        conn: &Db,
        build: impl FnOnce() -> Result<Value, E>,
    ) -> Result<Value, E> {
        let Some(path) = Self::db_path(conn) else {
            return build();
        };
        let Some((mark, hit)) = Self::current_mark(&path, state_dir) else {
            return build();
        };
        if let Some(value) = hit {
            return Ok(value);
        }
        let built = build()?;
        Self::store(&path, mark, built.clone());
        Ok(built)
    }
}
