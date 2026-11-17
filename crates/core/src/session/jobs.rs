//! The folders `jobs/<session>/` of sessions that were given none: each goes "Keep logs for N days" after its newest
//! file, unless its session still runs. Works like `LastScreens::prune`.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::clock;
use crate::statedir::StateDir;

/// The job folders of one state folder.
pub struct JobFolders<'a> {
    state: &'a StateDir,
}

impl<'a> JobFolders<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// The daily step: a folder whose newest file is older than `keep_days` goes, but not one named in `live`.
    /// Returns how many went; a folder that cannot be read or deleted stays and is not counted.
    pub fn prune(&self, now: SystemTime, keep_days: u32, live: &HashSet<String>) -> usize {
        let limit = Duration::from_secs(u64::from(keep_days) * clock::DAY.unsigned_abs());
        let Ok(folder) = std::fs::read_dir(self.state.join("jobs")) else {
            return 0;
        };
        folder
            .flatten()
            .filter(|entry| !live.contains(entry.file_name().to_string_lossy().as_ref()))
            .filter(|entry| {
                newest(&entry.path())
                    .and_then(|newest| now.duration_since(newest).ok())
                    .is_some_and(|age| age > limit)
            })
            .filter(|entry| std::fs::remove_dir_all(entry.path()).is_ok())
            .count()
    }
}

/// The newest file under `path`; a folder with no file counts by its own time. `None` when anything cannot be read.
fn newest(path: &Path) -> Option<SystemTime> {
    let own = std::fs::symlink_metadata(path).ok()?.modified().ok()?;
    if !path.is_dir() {
        return Some(own);
    }
    let mut files = std::fs::read_dir(path).ok()?;
    files
        .try_fold(None, |latest: Option<SystemTime>, entry| {
            let one = newest(&entry.ok()?.path())?;
            Some(Some(latest.map_or(one, |latest| latest.max(one))))
        })
        .map(|latest| latest.unwrap_or(own))
}

#[cfg(test)]
#[path = "tests/jobs.rs"]
mod tests;
