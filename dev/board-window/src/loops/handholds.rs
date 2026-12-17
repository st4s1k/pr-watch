use crate::cmds::files::{object, update_record};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LASTS: u64 = 12 * 60 * 60;

pub struct HandHolds;

impl HandHolds {
    fn file(state: &Path) -> PathBuf {
        state.join("hand-builds.json")
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    fn live(hold: &Value, now: u64) -> bool {
        let young = hold["at"]
            .as_u64()
            .is_some_and(|at| now.saturating_sub(at) < LASTS);
        young
            && hold["folder"]
                .as_str()
                .is_some_and(|folder| Path::new(folder).is_dir())
    }

    pub fn holds(state: &Path, id: &str) -> bool {
        object(&Self::file(state))
            .get(id)
            .is_some_and(|hold| Self::live(hold, Self::now()))
    }

    pub fn holds_folder(state: &Path, name: &str) -> bool {
        let now = Self::now();
        object(&Self::file(state)).values().any(|hold| {
            Self::live(hold, now)
                && hold["folder"]
                    .as_str()
                    .and_then(|folder| Path::new(folder).file_name())
                    .is_some_and(|folder| folder == name)
        })
    }

    pub fn put(state: &Path, id: &str, folder: &str) -> bool {
        let _ = std::fs::create_dir_all(state);
        let hold = json!({ "folder": folder, "at": Self::now() });
        update_record(&Self::file(state), |record| {
            record.insert(id.to_string(), hold);
        })
        .is_ok()
    }

    pub fn drop(state: &Path, id: &str) {
        if Self::file(state).exists() {
            let _ = update_record(&Self::file(state), |record| {
                record.remove(id);
            });
        }
    }
}

#[cfg(test)]
#[path = "tests/handholds.rs"]
mod tests;
