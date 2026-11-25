// A log's lines with its past days: queue.log and the days in state/archive/ (queue-<day>.log, .gz after a day), oldest
// first, then the file's own, which holds today. It was io.ts's pastLogLines; the last 7 days (the archive may keep more).
// Also the Log card's lines (the read in Rust, part 4): the last 30 stamped lines of queue.log (and the archive days before it),
// newest first, each "<when> <the text, cut at character 240>". It was `data.log` in devboard/hooks/reader/progress.ts.
// A queue.log that is not there is an error, drawn red, never an empty log.
use super::when::When;
use super::Kept;
use crate::Error;
use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, Zoned};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;

/// The days of the archive to read
const KEEP_DAYS: i64 = 7;
/// A file is read whole up to this; a bigger one gives its last TAIL bytes (queue.log in some months)
const WHOLE: u64 = 4 * 1024 * 1024;
const TAIL: u64 = 4_000_000;
/// Lines the Log card shows
const MOST: usize = 30;
/// The stamp "2026-10-31 09:00" and its space: the text starts at character 17 and is cut at 240
const TEXT: std::ops::Range<usize> = 17..240;

/// A log at `path` with the archive days before it
pub struct PastLog<'a> {
    pub path: &'a Path,
}

impl PastLog<'_> {
    /// Python's splitlines: lines cut at \n, \r\n and \r, no last empty line for a closing newline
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

    /// The last TAIL bytes as text without their first, cut line
    fn tail(bytes: &[u8]) -> String {
        let text = String::from_utf8_lossy(bytes);
        text.split_once('\n')
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_default()
    }

    /// A plain log: whole, or its last TAIL bytes when bigger than WHOLE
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

    /// A zipped day, unzipped by gzip; its last TAIL bytes when bigger than WHOLE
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
            Self::tail(&bytes[bytes.len() - TAIL as usize..])
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }

    /// The day an archive file of `stem` holds ("queue-2026-10-28.log[.gz]"), else None
    fn day_of(name: &str, stem: &str) -> Option<String> {
        let day = name.strip_prefix(stem)?.strip_prefix('-')?;
        let day = day
            .strip_suffix(".gz")
            .unwrap_or(day)
            .strip_suffix(".log")?;
        day.parse::<Date>().ok().map(|_| day.to_string())
    }

    /// The lines of the log and of its archive days up to KEEP_DAYS before `today` ("2026-10-30")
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
            let text = if name.ends_with(".gz") {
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

    /// A line's stamp ("2026-10-31 09:00", in `now`'s zone), none for a line without one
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

    /// The Log card's lines of queue.log's `lines` (`there`: the file exists), seen at `now`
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
