// The watchdog as one typed value (the read in Rust, part 3): whether it runs (its command in the process table; red when
// ps could not say, never "Off"), the doctors it used in 12 h, the lanes that used all of them, and what it said last,
// from queue.log. It was watchdog() in devboard/hooks/reader/progress.ts.
use super::doctors::{self, Full};
use super::procs::{runs, Proc};
use super::{hm_of, Kept};
use crate::Error;
use jiff::civil::DateTime;
use jiff::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Watchdog {
    pub running: Result<bool, String>,
    pub doctors: usize,
    pub full: Vec<Full>,
    #[serde(default)]
    pub each: Vec<(String, usize)>,
    pub last: String,
}

/// Before it is read: not known, said so
impl Default for Watchdog {
    fn default() -> Self {
        Watchdog {
            running: Err("not read".into()),
            doctors: 0,
            full: vec![],
            each: vec![],
            last: String::new(),
        }
    }
}

impl Watchdog {
    /// The line for the header's "N not read": ps could not say whether it runs
    pub fn unread(&self) -> Vec<String> {
        self.running
            .as_ref()
            .err()
            .map(|why| format!("Watchdog: {why}"))
            .into_iter()
            .collect()
    }
}

/// The watchdog as of `now` (seconds since 1970): `log` is queue.log's lines, `table` the process table or why it is none
pub fn read(
    kept: &mut Kept,
    state: &Path,
    log: &[String],
    table: &Result<Vec<Proc>, Error>,
    now: i64,
) -> Watchdog {
    let (doctors, full, each) = doctors::read(kept, state, now);
    let running = table
        .as_ref()
        .map(|t| t.iter().any(|p| runs(&p.command, "watch")))
        .map_err(|why| why.to_string());
    Watchdog {
        running,
        doctors,
        full,
        each,
        last: lines(log, "").0,
    }
}

/// The text after the first `sep`, "" when it is not there
fn after<'a>(s: &'a str, sep: &str) -> &'a str {
    s.split_once(sep).map_or("", |(_, r)| r)
}

/// When "since the last look" begins, as "YYYY-MM-DDTHH:MM:SS": the look kept in state/.progress-seen, else 2 h ago
pub fn start(kept: &mut Kept, state: &Path, now: DateTime) -> String {
    let seen = kept.read(&state.join(".progress-seen")).unwrap_or_default();
    let seen = seen.trim();
    match seen
        .get(..19)
        .filter(|_| seen.len() == 19)
        .and_then(|s| s.parse::<DateTime>().ok())
    {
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
        format!(
            "{} {}",
            &l.chars().skip(11).take(5).collect::<String>(),
            after(l, "watchdog: ")
        )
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
