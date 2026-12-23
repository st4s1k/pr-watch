use std::any::{Any, TypeId};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde::de::DeserializeOwned;

use super::donecommits::DoneKept;
use super::hang::{LogEnd, Usual};
use super::listings::Listings;
use super::log::LogKept;
use super::partsrow::PartsKept;
use super::series::CachedLog;
use super::transcripts::Places;
use crate::cmds::files;
use crate::error::Error;

pub(crate) type Mark = Option<(SystemTime, u64)>;
type Shared = Arc<dyn Any + Send + Sync>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct BackfillMark {
    pub history: Mark,
    pub costs: Mark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct DbMark {
    pub db: Mark,
    pub wal: Mark,
}

#[derive(Default)]
pub struct Kept {
    files: HashMap<PathBuf, (Mark, Option<String>)>,
    pub reads: usize,
    pub parsed: usize,
    pub scanned: usize,
    pub listed: Listings,
    pub(crate) places: Places,
    pub(crate) asks: HashMap<String, String>,
    pub(crate) tags: HashMap<String, String>,
    pub(crate) shown: HashMap<String, Option<String>>,
    pub(crate) said: HashMap<Vec<String>, (Vec<Mark>, String)>,
    pub log: LogKept,
    pub(crate) quota_backfill: Option<BackfillMark>,
    pub(crate) usuals: HashMap<String, (LogEnd, Usual)>,
    pub parts: PartsKept,
    pub(crate) done: DoneKept,
    pub(crate) agy_cache: HashMap<PathBuf, (Mark, Arc<BTreeMap<String, CachedLog>>)>,
    pub(crate) prw_callers: HashMap<PathBuf, (DbMark, Arc<[String]>)>,
    typed: HashMap<(PathBuf, TypeId), (Mark, Option<Shared>)>,
}

impl Kept {
    pub fn read(&mut self, path: &Path) -> Option<String> {
        self.load(path, |p| fs::read_to_string(p).ok())
    }

    pub fn there(&mut self, path: &Path, label: &str) -> Result<Option<String>, Error> {
        match self.read(path) {
            Some(text) => Ok(Some(text)),
            None if self.files.get(path).is_some_and(|(m, _)| m.is_some()) => {
                Err(Error::Unread(format!("{label} cannot be read")))
            }
            None => Ok(None),
        }
    }

    pub fn load(
        &mut self,
        path: &Path,
        get: impl FnOnce(&Path) -> Option<String>,
    ) -> Option<String> {
        let mark = mark(path);
        if let Some((was, text)) = self.files.get(path) {
            if *was == mark {
                return text.clone();
            }
        }
        let text = mark.and_then(|_| get(path));
        self.reads += 1;
        self.files.insert(path.to_path_buf(), (mark, text.clone()));
        text
    }

    pub fn parsed<T: DeserializeOwned + Send + Sync + 'static>(
        &mut self,
        path: &Path,
    ) -> Option<Arc<T>> {
        let mark = mark(path);
        let key = (path.to_path_buf(), TypeId::of::<T>());
        if let Some((was, value)) = self.typed.get(&key) {
            if *was == mark {
                return value.clone().and_then(|v| v.downcast().ok());
            }
        }
        self.reads += 1;
        let value = mark
            .and_then(|_| fs::read_to_string(path).ok())
            .and_then(|text| {
                self.parsed += 1;
                serde_json::from_str::<T>(&text).ok().map(Arc::new)
            });
        let shared = value.clone().map(|v| v as Shared);
        self.typed.insert(key, (mark, shared));
        value
    }

    pub fn json(&mut self, path: &Path) -> Option<serde_json::Value> {
        serde_json::from_str(&self.read(path)?).ok()
    }
}

pub(crate) fn mark(path: &Path) -> Mark {
    fs::metadata(path)
        .ok()
        .map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
}

pub(crate) fn db_mark(path: &Path) -> DbMark {
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    DbMark {
        db: mark(path),
        wal: mark(Path::new(&wal)),
    }
}

pub fn save(file: &Path, text: &str) -> bool {
    files::put_unique(file, text).is_ok()
}
