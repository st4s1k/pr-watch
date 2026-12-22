use super::jobs::{walk, Walked};
use super::kept::{mark, Mark};
use super::when::When;
use super::Kept;
use crate::Error;
use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, Zoned};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const KEEP_DAYS: i64 = 7;
const WHOLE: u64 = 4 * 1024 * 1024;
const TAIL: u64 = 4_000_000;
const MOST: usize = 30;
const TEXT: std::ops::Range<usize> = 17..240;

#[derive(Default)]
pub struct LogKept {
    pub split: usize,
    pub walked: usize,
    path: PathBuf,
    days: Vec<(PathBuf, Mark)>,
    at: Mark,
    #[expect(clippy::rc_buffer)]
    lines: Arc<Vec<String>>,
    walk: Option<Arc<Walked>>,
    past: usize,
    read: u64,
    open: usize,
}

impl LogKept {
    pub(crate) fn walk(&mut self) -> Arc<Walked> {
        let (lines, walked) = (&self.lines, &mut self.walked);
        let made = self.walk.get_or_insert_with(|| {
            *walked += 1;
            Arc::new(walk(lines))
        });
        Arc::clone(made)
    }

    fn cut(&mut self, text: &str) -> Vec<String> {
        let lines = PastLog::split_lines(text);
        self.split += lines.len();
        lines
    }

    fn past(&mut self, path: &Path, days: Vec<(PathBuf, Mark)>) {
        let mut lines = Vec::new();
        for (file, _) in &days {
            let text = if file.extension().is_some_and(|e| e == "gz") {
                PastLog::zipped(file)
            } else {
                PastLog::plain(file)
            };
            lines.extend(self.cut(&text.unwrap_or_default()));
        }
        *self = LogKept {
            split: self.split,
            walked: self.walked,
            path: path.to_path_buf(),
            days,
            past: lines.len(),
            lines: Arc::new(lines),
            ..LogKept::default()
        };
    }

    fn today(&mut self, path: &Path, at: Mark) {
        self.at = at;
        self.walk = None;
        let size = at.map_or(0, |(_, size)| size);
        let from = if size < self.read || size > WHOLE {
            0
        } else {
            self.read
        };
        let keep = if from == 0 {
            self.past
        } else {
            self.lines.len() - self.open
        };
        let bytes = if size > WHOLE {
            PastLog::plain(path).map(String::into_bytes)
        } else {
            PastLog::from_byte(path, from)
        }
        .unwrap_or_default();
        let ended = if size > WHOLE {
            0
        } else {
            bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1)
        };
        let (whole, open) = bytes.split_at(ended);
        let whole = self.cut(&String::from_utf8_lossy(whole));
        let open = self.cut(&String::from_utf8_lossy(open));
        self.read = from + u64::try_from(ended).unwrap_or(u64::MAX);
        self.open = open.len();
        let lines = Arc::make_mut(&mut self.lines);
        lines.truncate(keep);
        lines.extend(whole);
        lines.extend(open);
    }
}

pub struct PastLog<'a> {
    pub path: &'a Path,
}

impl PastLog<'_> {
    pub fn of_state(state: &Path) -> Vec<String> {
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        let lines = PastLog {
            path: &state.join("queue.log"),
        }
        .lines(&mut Kept::default(), &today);
        Arc::unwrap_or_clone(lines)
    }

    pub(crate) fn split_lines(text: &str) -> Vec<String> {
        let mut lines: Vec<String> = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .map(String::from)
            .collect();
        if lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines
    }

    fn tail(bytes: &[u8]) -> String {
        let text = String::from_utf8_lossy(bytes);
        text.split_once('\n')
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_default()
    }

    fn plain(path: &Path) -> Option<String> {
        let mut file = File::open(path).ok()?;
        let size = file.metadata().ok()?.len();
        if size > WHOLE {
            file.seek(SeekFrom::Start(size - TAIL)).ok()?;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(if size > WHOLE {
            Self::tail(&bytes)
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }

    fn from_byte(path: &Path, at: u64) -> Option<Vec<u8>> {
        let mut file = File::open(path).ok()?;
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    fn zipped(path: &Path) -> Option<String> {
        let out = Command::new("/usr/bin/gzip")
            .arg("-dc")
            .arg(path)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let bytes = out.stdout;
        Some(if bytes.len() as u64 > WHOLE {
            let tail = usize::try_from(TAIL).unwrap_or(usize::MAX);
            Self::tail(&bytes[bytes.len() - tail..])
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }

    fn day_of(name: &str, stem: &str) -> Option<String> {
        let day = name.strip_prefix(stem)?.strip_prefix('-')?;
        let day = day
            .strip_suffix(".gz")
            .unwrap_or(day)
            .strip_suffix(".log")?;
        day.parse::<Date>().ok().map(|_| day.to_string())
    }

    fn days(&self, today: &str) -> Vec<(PathBuf, Mark)> {
        let path = self.path;
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let dir = path.parent().unwrap_or(Path::new(".")).join("archive");
        let today = today.parse::<Date>().ok();
        let mut days: Vec<(String, String)> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_str()?.to_string();
                let day = Self::day_of(&name, stem)?;
                let age = today?.since(day.parse::<Date>().ok()?).ok()?.get_days();
                (i64::from(age) <= KEEP_DAYS).then_some((day, name))
            })
            .collect();
        days.sort();
        days.into_iter()
            .map(|(_, name)| {
                let file = dir.join(name);
                let at = mark(&file);
                (file, at)
            })
            .collect()
    }

    pub fn lines(&self, kept: &mut Kept, today: &str) -> Arc<Vec<String>> {
        let days = self.days(today);
        let at = mark(self.path);
        let log = &mut kept.log;
        let past = log.path != self.path || log.days != days;
        if past {
            kept.reads += days.len();
            log.past(self.path, days);
        }
        if past || log.at != at {
            kept.reads += 1;
            log.today(self.path, at);
        }
        Arc::clone(&log.lines)
    }

    fn stamp(line: &str, now: &Zoned) -> Option<Timestamp> {
        let head = line.get(..16)?.replace(' ', "T");
        Some(
            head.parse::<DateTime>()
                .ok()?
                .to_zoned(now.time_zone().clone())
                .ok()?
                .timestamp(),
        )
    }

    pub fn card(lines: &[String], there: bool, now: &Zoned) -> Result<Vec<String>, Error> {
        if !there {
            return Err(Error::Unread("state/queue.log is not there".into()));
        }
        Ok(lines
            .iter()
            .rev()
            .filter_map(|line| Some((Self::stamp(line, now)?, line)))
            .take(MOST)
            .map(|(at, line)| {
                format!(
                    "{} {}",
                    When::said(at, now),
                    line.chars()
                        .skip(TEXT.start)
                        .take(TEXT.len())
                        .collect::<String>()
                )
            })
            .collect())
    }
}
