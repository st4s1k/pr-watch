#![allow(clippy::disallowed_methods)]
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::clock;
use crate::statedir::StateDir;

pub struct JobFolders<'a> {
    state: &'a StateDir,
}

impl<'a> JobFolders<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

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
