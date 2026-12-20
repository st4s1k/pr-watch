use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use prw_types::uncounted;

const POLL_MS: u64 = 10_000;
const LIMIT_S: u64 = 540;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Mark {
    pub pid: u32,
    pub since: i64,
    pub folder: String,
    pub key: Option<String>,
}

pub struct Macwait<'a> {
    state: &'a StateDir,
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(default)
}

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
        let kept = crate::safefile::SafeFile::write(
            &file,
            serde_json::to_string(&mark).unwrap_or_default().as_bytes(),
        );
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

    pub fn live(&self) -> Vec<Mark> {
        let now = clock::now();
        let mut marks: Vec<Mark> = fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let text = fs::read_to_string(entry.path()).ok()?;
                let mark = serde_json::from_str::<Mark>(&text).ok()?;
                if !Computer::alive(mark.pid) {
                    let _ = fs::remove_file(entry.path());
                    return None;
                }
                Some(mark)
            })
            .filter(|mark| uncounted::awake(mark.since, now) <= LIMIT_S.cast_signed() + 60)
            .collect();
        marks.sort_by_key(|mark| mark.since);
        marks
    }
}

#[cfg(test)]
#[path = "tests/macwait.rs"]
mod tests;
