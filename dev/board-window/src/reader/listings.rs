use super::brainlog::BrainLog;
use super::transcripts::agy_log_at;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BRAIN_TTL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq)]
struct DirMark {
    mtime: SystemTime,
    nlink: u64,
}

struct BrainScan {
    dir_mark: Option<DirMark>,
    at: Instant,
    logs: Arc<[BrainLog]>,
}

fn dir_mark(dir: &Path) -> Option<DirMark> {
    let meta = fs::metadata(dir).ok()?;
    let mtime = meta.modified().ok()?;
    #[cfg(unix)]
    let nlink = {
        use std::os::unix::fs::MetadataExt;
        meta.nlink()
    };
    #[cfg(not(unix))]
    let nlink = 0;
    Some(DirMark { mtime, nlink })
}

#[derive(Default)]
pub struct Listings {
    pub apart: bool,
    pub lists: HashMap<PathBuf, usize>,
    pub stats: usize,
    open: bool,
    names: HashMap<PathBuf, Arc<[String]>>,
    brain: HashMap<PathBuf, BrainScan>,
    old: HashMap<PathBuf, HashMap<String, BrainLog>>,
}

impl Listings {
    pub fn begin(&mut self) {
        self.open = !self.apart;
        self.names.clear();
    }

    pub fn end(&mut self) {
        self.open = false;
        self.names.clear();
    }

    pub fn names(&mut self, dir: &Path) -> Arc<[String]> {
        if let Some(hit) = self.names.get(dir) {
            return Arc::clone(hit);
        }
        *self.lists.entry(dir.to_path_buf()).or_default() += 1;
        let names: Arc<[String]> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        if self.open {
            self.names.insert(dir.to_path_buf(), Arc::clone(&names));
        }
        names
    }

    pub fn brain(&mut self, dir: &Path, since: i64) -> Arc<[BrainLog]> {
        self.brain_at(dir, since, Instant::now())
    }

    pub fn brain_at(&mut self, dir: &Path, since: i64, now: Instant) -> Arc<[BrainLog]> {
        let mark = dir_mark(dir);
        if !self.apart {
            if let Some(hit) = self.brain.get(dir) {
                if hit.dir_mark == mark && now.saturating_duration_since(hit.at) < BRAIN_TTL {
                    return Arc::clone(&hit.logs);
                }
            }
        }
        *self.lists.entry(dir.to_path_buf()).or_default() += 1;
        let mut old = self.old.remove(dir).unwrap_or_default();
        let mut still = HashMap::new();
        let mut found = Vec::new();
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let sid = entry.file_name().to_string_lossy().to_string();
            if let Some(was) = old.remove(&sid) {
                found.push(was.clone());
                still.insert(sid, was);
                continue;
            }
            let Some(log) = agy_log_at(dir, &sid) else {
                continue;
            };
            self.stats += 1;
            let Ok(meta) = fs::metadata(&log) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .and_then(|d| i64::try_from(d.as_secs()).ok())
                .unwrap_or(0);
            let log = BrainLog {
                sid,
                log,
                mtime,
                len: meta.len(),
            };
            if log.mtime < since {
                still.insert(log.sid.clone(), log.clone());
            }
            found.push(log);
        }
        self.old.insert(dir.to_path_buf(), still);
        let found: Arc<[BrainLog]> = found.into();
        if !self.apart {
            self.brain.insert(
                dir.to_path_buf(),
                BrainScan {
                    dir_mark: mark,
                    at: now,
                    logs: Arc::clone(&found),
                },
            );
        }
        found
    }
}
