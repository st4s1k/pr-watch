//! A session that waits for the computer leaves a mark while it waits, so PR Watch's own test runs and `prw mac-waits`
//! know: `macwait/<pid>.json` in the state folder. A mark whose process is gone, or older than the limit, counts as none.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::computer::Computer;
use crate::statedir::StateDir;

/// How often a waiting guard looks at the load, and how long it waits at most (a hook may run 10 min).
const POLL_MS: u64 = 10_000;
const LIMIT_S: u64 = 540;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Mark {
    pub pid: u32,
    pub since: i64,
    pub folder: String,
    pub key: Option<String>,
}

/// The marks of the sessions that wait for the computer, in one state folder.
pub struct Macwait<'a> {
    state: &'a StateDir,
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(default)
}

/// The ticket key a path names (the last one): capital letters, a dash, digits (`ABC-5169`).
pub fn key_of(path: &str) -> Option<String> {
    let pieces: Vec<&str> = path
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .flat_map(|token| token.split('-'))
        .collect();
    pieces
        .windows(2)
        .filter(|pair| {
            let (name, number) = (pair[0], pair[1]);
            name.starts_with(|c: char| c.is_ascii_uppercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && number.starts_with(|c: char| c.is_ascii_digit())
        })
        .map(|pair| {
            let digits: String = pair[1].chars().take_while(char::is_ascii_digit).collect();
            format!("{}-{digits}", pair[0])
        })
        .next_back()
}

impl<'a> Macwait<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn folder(&self) -> PathBuf {
        self.state.join("macwait")
    }

    /// Waits while the computer is loaded, with a mark for `prw mac-waits`; goes on when the load drops or at the limit.
    pub fn hold(&self, work: &str) {
        if !Computer::loaded() {
            return;
        }
        let mark = Mark {
            pid: std::process::id(),
            since: clock::now(),
            folder: work.to_string(),
            key: key_of(work),
        };
        let file = self.folder().join(format!("{}.json", mark.pid));
        let kept = fs::create_dir_all(self.folder())
            .and_then(|()| fs::write(&file, serde_json::to_string(&mark).unwrap_or_default()));
        let (poll, limit) = (
            Duration::from_millis(setting("PRW_MACWAIT_POLL_MS", POLL_MS)),
            Duration::from_secs(setting("PRW_MACWAIT_LIMIT_S", LIMIT_S)),
        );
        let start = Instant::now();
        while Computer::loaded() && start.elapsed() < limit {
            std::thread::sleep(poll);
        }
        if kept.is_ok() {
            let _ = fs::remove_file(file);
        }
    }

    /// The marks of sessions that wait now, oldest first.
    pub fn live(&self) -> Vec<Mark> {
        let now = clock::now();
        let mut marks: Vec<Mark> = fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Mark>(&text).ok())
            .filter(|mark| Computer::alive(mark.pid) && now - mark.since <= LIMIT_S as i64 + 60)
            .collect();
        marks.sort_by_key(|mark| mark.since);
        marks
    }
}
