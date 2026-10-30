//! The lines of a log: today's file, and the archived days in front of it.
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use flate2::read::MultiGzDecoder;
use prw_core::{clock, log, paths};

/// A log line starts with its stamp, `YYYY-MM-DDTHH:MM:SSZ `.
pub fn is_entry(line: &str) -> bool {
    line.len() > 20
        && line.is_char_boundary(20)
        && clock::parse(&line[..10]).is_some()
        && line.as_bytes()[10] == b'T'
        && line.as_bytes()[19] == b'Z'
        && line.as_bytes()[20] == b' '
}

/// The lines of the archived days of log `name` within `keep_days`, oldest first.
pub fn archived(state_dir: &Path, name: &str, keep_days: u32, now: i64) -> Vec<String> {
    let prefix = format!("{name}-");
    let mut days: Vec<(String, std::path::PathBuf)> = fs::read_dir(paths::archive(state_dir))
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
            lines.extend(text.lines().filter(|line| is_entry(line)).map(String::from));
        }
    }
    lines
}

/// Today's file and the archived days before it: every entry, oldest first.
pub fn all(state_dir: &Path, name: &str, keep_days: u32, now: i64) -> Vec<String> {
    let mut lines = archived(state_dir, name, keep_days, now);
    let today = fs::read_to_string(paths::log(state_dir, name)).unwrap_or_default();
    lines.extend(
        today
            .lines()
            .filter(|line| is_entry(line))
            .map(String::from),
    );
    lines
}
