//! The lines of a log: today's file, and the archived days in front of it.
use std::fs::{self, File};
use std::io::Read;

use flate2::read::MultiGzDecoder;
use prw_core::statedir::StateDir;
use prw_core::{clock, log};

/// One log of the sheet: `name` is `events`, `actions`, `errors` or `settings`; only `events`, `actions` and `settings`
/// have a file of lines for `archived` and `all`.
pub struct LogFile<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

impl LogFile<'_> {
    /// A log line starts with its stamp, `YYYY-MM-DDTHH:MM:SSZ `.
    pub(crate) fn is_entry(line: &str) -> bool {
        line.len() > 20
            && line.is_char_boundary(20)
            && clock::parse(&line[..10]).is_some()
            && line.as_bytes()[10] == b'T'
            && line.as_bytes()[19] == b'Z'
            && line.as_bytes()[20] == b' '
    }

    /// The file of the log for "Show the file", None for a name that is not a log of the sheet.
    pub fn path(&self) -> Option<std::path::PathBuf> {
        match self.name {
            "events" | "actions" => Some(self.state_dir.log(self.name)),
            "errors" => Some(self.state_dir.db()),
            _ => None,
        }
    }

    /// The lines of the archived days of the log within `keep_days`, oldest first.
    pub(crate) fn archived(&self, keep_days: u32, now: i64) -> Vec<String> {
        let prefix = format!("{}-", self.name);
        let mut days: Vec<(String, std::path::PathBuf)> = fs::read_dir(self.state_dir.archive())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let file = entry.file_name().to_string_lossy().into_owned();
                let day = file
                    .strip_prefix(&prefix)?
                    .strip_suffix(".log.gz")?
                    .to_string();
                (!log::expired(&day, now, keep_days)).then(|| (day, entry.path()))
            })
            .collect();
        days.sort();
        let mut lines = Vec::new();
        for (_, path) in days {
            let mut text = String::new();
            if File::open(path)
                .map(MultiGzDecoder::new)
                .and_then(|mut gz| gz.read_to_string(&mut text))
                .is_ok()
            {
                lines.extend(
                    text.lines()
                        .filter(|line| Self::is_entry(line))
                        .map(String::from),
                );
            }
        }
        lines
    }

    /// Today's file and the archived days before it: every entry, oldest first.
    pub(crate) fn all(&self, keep_days: u32, now: i64) -> Vec<String> {
        let mut lines = self.archived(keep_days, now);
        let today = fs::read_to_string(self.state_dir.log(self.name)).unwrap_or_default();
        lines.extend(
            today
                .lines()
                .filter(|line| Self::is_entry(line))
                .map(String::from),
        );
        lines
    }
}
