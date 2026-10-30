// What the watchdog said, from queue.log (part 3 of the item): its last line, and its lines since the last look.
// Twin of the log-only part of watchdog() in devboard/hooks/reader/progress.ts. The doctors it used come with the lanes.
use super::{hm_of, Kept};
use jiff::civil::DateTime;
use jiff::ToSpan;
use serde_json::{json, Value};
use std::path::Path;

/// The text after the first `sep`, "" when it is not there
fn after<'a>(s: &'a str, sep: &str) -> &'a str {
    s.split_once(sep).map_or("", |(_, r)| r)
}

/// When "since the last look" begins, as "YYYY-MM-DDTHH:MM:SS": the look kept in state/.progress-seen, else 2 h ago
pub fn start(kept: &mut Kept, state: &Path, now: DateTime) -> String {
    let seen = kept.read(&state.join(".progress-seen")).unwrap_or_default();
    let seen = seen.trim();
    match seen.get(..19).filter(|_| seen.len() == 19).and_then(|s| s.parse::<DateTime>().ok()) {
        Some(at) => at.strftime("%Y-%m-%dT%H:%M:%S").to_string(),
        None => (now - 2.hours()).strftime("%Y-%m-%dT%H:%M:%S").to_string(),
    }
}

/// A line's stamp as "YYYY-MM-DDTHH:MM:00", none for a line without one
fn stamp(line: &str) -> Option<String> {
    let head = line.get(..16)?;
    head.replace(' ', "T").parse::<DateTime>().ok()?;
    Some(format!("{}:00", head.replace(' ', "T")))
}

/// The watchdog's `last` and `since`: its last line ("07:31 the words"), and its lines after `start` ("words (07:31)")
pub fn lines(log: &[String], start: &str) -> (String, Vec<String>) {
    let said: Vec<&String> = log.iter().filter(|l| l.contains(" watchdog: ")).collect();
    let last = said.last().map_or(String::new(), |l| {
        format!("{} {}", &l.chars().skip(11).take(5).collect::<String>(), after(l, "watchdog: "))
    });
    let since = said
        .iter()
        .filter(|l| stamp(l).is_some_and(|at| at.as_str() > start))
        .map(|l| {
            let tail: String = l.chars().skip(11).collect();
            format!("{} ({})", after(&tail, "watchdog: "), hm_of(l))
        })
        .collect();
    (last, since)
}

/// The same as the fields of the read
pub fn fields(log: &[String], start: &str) -> Value {
    let (last, since) = lines(log, start);
    json!({ "last": last, "since": since })
}
