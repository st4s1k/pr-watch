use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::stamps::Stamps;
use prw_core::filelock::FileLock;
use prw_types::statedir::StateDir;

const MARK: &str = "ondemand";
const DAY: u64 = 86_400;

pub struct OnDemand<'a> {
    state: &'a StateDir,
}

impl<'a> OnDemand<'a> {
    pub fn of(state: &'a StateDir) -> OnDemand<'a> {
        OnDemand { state }
    }

    pub(crate) fn read(clone: &Path) {
        Stamps::of(clone).touch(MARK, SystemTime::now());
    }

    pub fn drop_unread(&self, days: u32) -> Vec<String> {
        let folder = self.state.checkouts().join(".repos");
        let Ok(entries) = fs::read_dir(&folder) else {
            return Vec::new();
        };
        let limit = Duration::from_secs(u64::from(days) * DAY);
        let mut dropped = Vec::new();
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let unread = Stamps::of(&entry.path())
                .age(MARK)
                .is_some_and(|age| age > limit);
            if !unread {
                continue;
            }
            let Ok(Some(_alone)) = FileLock::try_take(&folder.join(format!("{name}.lock"))) else {
                continue;
            };
            if fs::remove_dir_all(entry.path()).is_ok() {
                dropped.push(name);
            }
        }
        dropped
    }
}

#[cfg(test)]
#[path = "tests/ondemand.rs"]
mod tests;
