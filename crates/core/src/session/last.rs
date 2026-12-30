use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::log::OrLog;
use prw_types::clock;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;

pub struct LastScreens<'a> {
    state: &'a StateDir,
}

impl<'a> LastScreens<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn keep(&self, id: &SessionId, screen: &Value, how: &str, ended: i64) {
        let mut last = screen.clone();
        last["ended"] = clock::stamp(ended).into();
        last["how"] = how.into();
        let file = self.state.session_screen(id);
        if let Some(folder) = file.parent() {
            crate::safefile::SafeFile::create_private_dir(folder).or_log("last screen");
        }
        crate::safefile::SafeFile::write_private(&file, last.to_string().as_bytes())
            .or_log("last screen");
    }

    pub fn of(&self, id: &SessionId) -> Option<Value> {
        let text = std::fs::read_to_string(self.state.session_screen(id)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn prune(&self, now: SystemTime, keep_days: u32) -> usize {
        let limit = Duration::from_secs(u64::from(keep_days) * clock::DAY.unsigned_abs());
        let Ok(folder) = std::fs::read_dir(self.state.join("sessions")) else {
            return 0;
        };
        folder
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".screen"))
            .filter(|entry| {
                let kept = entry.metadata().and_then(|meta| meta.modified()).ok();
                kept.and_then(|kept| now.duration_since(kept).ok())
                    .is_some_and(|age| age > limit)
            })
            .filter(|entry| std::fs::remove_file(entry.path()).is_ok())
            .count()
    }
}

#[cfg(test)]
#[path = "tests/last.rs"]
mod tests;
