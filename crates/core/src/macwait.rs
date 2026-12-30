use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use crate::log::OrLog;
use crate::safefile::SafeFile;

const POLL_MS: u64 = 10_000;
const LIMIT_S: u64 = 540;
const SLACK_S: i64 = 60;
pub const BUILD_LIMIT: Duration = Duration::from_mins(30);

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Wait {
    #[default]
    Mac,
    Build {
        of: Option<String>,
        waiter: Option<String>,
    },
}

impl Wait {
    fn limit(&self) -> i64 {
        let seconds = match self {
            Wait::Mac => LIMIT_S,
            Wait::Build { .. } => BUILD_LIMIT.as_secs(),
        };
        seconds.cast_signed() + SLACK_S
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Mark {
    pub pid: u32,
    pub since: i64,
    pub folder: String,
    pub key: Option<String>,
    #[serde(default)]
    pub wait: Wait,
}

pub struct Held {
    file: PathBuf,
    mark: Mark,
}

impl Held {
    pub fn turn_to(&mut self, wait: Wait) {
        if self.mark.wait != wait {
            self.mark.wait = wait;
            self.write();
        }
    }

    fn write(&self) {
        serde_json::to_vec(&self.mark)
            .map_err(std::io::Error::from)
            .and_then(|text| SafeFile::write(&self.file, &text))
            .or_log("wait mark");
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        remove_mark(&self.file);
    }
}

fn remove_mark(path: &std::path::Path) {
    if let Err(why) = fs::remove_file(path) {
        if why.kind() != std::io::ErrorKind::NotFound {
            tracing::debug!(path = %path.display(), %why, "could not remove wait mark");
        }
    }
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
        let _held = self.begin(work, Wait::Mac);
        let (poll, limit) = (
            Duration::from_millis(setting("PRW_MACWAIT_POLL_MS", POLL_MS)),
            Duration::from_secs(setting("PRW_MACWAIT_LIMIT_S", LIMIT_S)),
        );
        let start = Instant::now();
        while Computer::loaded() && start.elapsed() < limit {
            std::thread::sleep(poll);
        }
    }

    pub fn begin(&self, work: &str, wait: Wait) -> Held {
        let mark = Mark {
            pid: std::process::id(),
            since: clock::now(),
            folder: work.to_string(),
            key: key_of(work),
            wait,
        };
        let held = Held {
            file: self.folder().join(format!("{}.json", mark.pid)),
            mark,
        };
        held.write();
        held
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
                    remove_mark(&entry.path());
                    return None;
                }
                Some(mark)
            })
            .filter(|mark| uncounted::awake(mark.since, now) <= mark.wait.limit())
            .collect();
        marks.sort_by_key(|mark| mark.since);
        marks
    }
}

#[cfg(test)]
#[path = "tests/macwait.rs"]
mod tests;
