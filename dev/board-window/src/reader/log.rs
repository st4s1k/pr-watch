use super::when::When;
use super::Kept;
use crate::Error;
use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, Zoned};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;

const KEEP_DAYS: i64 = 7;
const WHOLE: u64 = 4 * 1024 * 1024;
const TAIL: u64 = 4_000_000;
const MOST: usize = 30;
const TEXT: std::ops::Range<usize> = 17..240;

pub struct PastLog<'a> {
    pub path: &'a Path,
}

impl PastLog<'_> {
    pub fn of_state(state: &Path) -> Vec<String> {
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        PastLog {
            path: &state.join("queue.log"),
        }
        .lines(&mut Kept::default(), &today)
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

    pub fn lines(&self, kept: &mut Kept, today: &str) -> Vec<String> {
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
        let mut lines = Vec::new();
        for (_, name) in days {
            let file = dir.join(&name);
            let text = if file.extension().is_some_and(|e| e == "gz") {
                kept.load(&file, Self::zipped)
            } else {
                kept.load(&file, Self::plain)
            };
            lines.extend(Self::split_lines(&text.unwrap_or_default()));
        }
        lines.extend(Self::split_lines(
            &kept.load(path, Self::plain).unwrap_or_default(),
        ));
        lines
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
        let stamped: Vec<(Timestamp, &String)> = lines
            .iter()
            .filter_map(|l| Some((Self::stamp(l, now)?, l)))
            .collect();
        let skip = stamped.len().saturating_sub(MOST);
        Ok(stamped[skip..]
            .iter()
            .rev()
            .map(|(at, line)| {
                format!(
                    "{} {}",
                    When::said(*at, now),
                    line.chars()
                        .skip(TEXT.start)
                        .take(TEXT.len())
                        .collect::<String>()
                )
            })
            .collect())
    }
}
