// A log's lines with its past days: queue.log and the days in state/archive/ (queue-<day>.log, .gz after a day), oldest
// first, then the file's own, which holds today. Twin of io.ts's pastLogLines; the last 7 days (the archive may keep more).
use super::Kept;
use jiff::civil::Date;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;

/// The days of the archive to read
const KEEP_DAYS: i64 = 7;
/// A file is read whole up to this; a bigger one gives its last TAIL bytes (queue.log in some months)
const WHOLE: u64 = 4 * 1024 * 1024;
const TAIL: u64 = 4_000_000;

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
    text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default()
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
        tail(&bytes)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// A zipped day, unzipped by gzip; its last TAIL bytes when bigger than WHOLE
fn zipped(path: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/gzip").arg("-dc").arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let bytes = out.stdout;
    Some(if bytes.len() as u64 > WHOLE {
        tail(&bytes[bytes.len() - TAIL as usize..])
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The day an archive file of `stem` holds ("queue-2026-10-28.log[.gz]"), else None
fn day_of(name: &str, stem: &str) -> Option<String> {
    let day = name.strip_prefix(stem)?.strip_prefix('-')?;
    let day = day.strip_suffix(".gz").unwrap_or(day).strip_suffix(".log")?;
    day.parse::<Date>().ok().map(|_| day.to_string())
}

/// The lines of the log at `path` and of its archive days up to KEEP_DAYS before `today` ("2026-10-30")
pub fn past_lines(kept: &mut Kept, path: &Path, today: &str) -> Vec<String> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let dir = path.parent().unwrap_or(Path::new(".")).join("archive");
    let today = today.parse::<Date>().ok();
    let mut days: Vec<(String, String)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            let day = day_of(&name, stem)?;
            let age = today?.since(day.parse::<Date>().ok()?).ok()?.get_days();
            (i64::from(age) <= KEEP_DAYS).then_some((day, name))
        })
        .collect();
    days.sort();
    let mut lines = Vec::new();
    for (_, name) in days {
        let file = dir.join(&name);
        let text = if name.ends_with(".gz") {
            kept.load(&file, zipped)
        } else {
            kept.load(&file, plain)
        };
        lines.extend(split_lines(&text.unwrap_or_default()));
    }
    lines.extend(split_lines(&kept.load(path, plain).unwrap_or_default()));
    lines
}
