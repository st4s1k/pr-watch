//! The last screen of a session: the host writes it as its program ends, so the page can show what an ended session
//! looked like. One small file for each session (`StateDir::session_screen`), gone after "Keep logs for N days".
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::clock;
use crate::statedir::StateDir;

/// The kept last screens of one state folder.
pub struct LastScreens<'a> {
    state: &'a StateDir,
}

impl<'a> LastScreens<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// Keeps `screen` (`cols`, `rows`, `ansi`: the host's answer to a screen request) as the session's last one, with the
    /// time it ended and `how` its program ended ("Success", "Terminated by Killed: 9"). Written to a side file first, so a reader never sees half of it.
    pub fn keep(&self, id: &str, screen: &Value, how: &str, ended: i64) {
        let mut last = screen.clone();
        last["ended"] = clock::stamp(ended).into();
        last["how"] = how.into();
        let file = self.state.session_screen(id);
        let side = file.with_extension("screen.part");
        if std::fs::write(&side, last.to_string()).is_ok() {
            let _ = std::fs::rename(&side, &file);
        }
    }

    /// The session's last screen: `cols`, `rows`, `ansi` and `ended`; none when it was never kept.
    pub fn of(&self, id: &str) -> Option<Value> {
        let text = std::fs::read_to_string(self.state.session_screen(id)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// The daily step: a last screen older than `keep_days` goes. Returns how many went.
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
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_last_screen_goes_after_the_keep_days_and_not_before() {
        let dir =
            StateDir::new(std::env::temp_dir().join(format!("prw-last-{}", std::process::id())));
        std::fs::create_dir_all(dir.join("sessions")).unwrap();
        LastScreens::new(&dir).keep(
            "a",
            &json!({"cols": 80, "rows": 24, "ansi": "x"}),
            "Success",
            1_000,
        );
        assert_eq!(
            LastScreens::new(&dir).of("a").unwrap()["ended"],
            clock::stamp(1_000)
        );
        assert_eq!(LastScreens::new(&dir).of("a").unwrap()["how"], "Success");
        let kept_now = SystemTime::now();
        assert_eq!(
            LastScreens::new(&dir).prune(kept_now + Duration::from_secs(6 * 86_400), 7),
            0
        );
        assert_eq!(
            LastScreens::new(&dir).prune(kept_now + Duration::from_secs(8 * 86_400), 7),
            1
        );
        assert!(LastScreens::new(&dir).of("a").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
