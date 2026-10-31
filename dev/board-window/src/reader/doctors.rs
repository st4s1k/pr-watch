// The watchdog's doctors, from the lanes' files (part 3 of the item): the most any lane used in 12 h, and each lane that
// used all 3. Twin of doctors() in devboard/hooks/reader/doctors.ts. Whether a full lane is down comes with the lanes.
use super::Kept;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

const HOURS_12: i64 = 43200;
/// Doctor sessions per lane in 12 h
pub const MOST: usize = 3;

/// A lane that used all its doctors: its key, its name, how many it used, when one is free again ("HH:MM"), and whether
/// it is down (that comes with the lanes)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Full {
    pub lane: String,
    pub name: String,
    pub used: usize,
    pub free: String,
    pub down: bool,
}

/// The lanes table's columns the doctors need: id, state name, session (the watchdog's key), label
const LANES: [(&str, &str, &str, &str); 8] = [
    ("app", "queue", "runner", "the runner"),
    ("bugs", "bugs", "bugs", "the bug runner"),
    ("tests", "testfix", "testfix", "the tests runner"),
    ("tools", "tools", "tools", "the tools runner"),
    ("rust", "rust", "rust", "the Rust runner"),
    ("suite", "tests", "tests", "the tests job"),
    ("errors", "errors", "errors", "the errors loop"),
    ("health", "health", "health", "the health loop"),
];

/// The times in a tries mark's text: the numbers in it, in seconds since 1970
fn tries_in(text: &str) -> Vec<i64> {
    text.split_whitespace()
        .filter(|t| t.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|t| t.parse().ok())
        .collect()
}

/// The tries mark of a lane file's text: "" when it is none, or the file is no JSON
fn mark(text: Option<String>) -> String {
    let v: Option<Value> = text.and_then(|t| serde_json::from_str(&t).ok());
    v.as_ref()
        .and_then(|v| v.get("tries"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// "HH:MM" of that time on this Mac's clock
fn hm(secs: i64) -> String {
    let at = Timestamp::from_second(secs).unwrap_or_default();
    at.to_zoned(jiff::tz::TimeZone::system()).strftime("%H:%M").to_string()
}

/// The watchdog's `doctors` and `full` as of `now` (seconds since 1970)
pub fn read(kept: &mut Kept, state: &Path, now: i64) -> (usize, Vec<Full>) {
    let moved = kept.read(&state.join(".lane-ids")).is_some(); // the files are named by the ids
    let mut names: Vec<String> = std::fs::read_dir(state)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    let (mut most, mut full) = (0, Vec::new());
    for file in names {
        let Some(named) = file.strip_prefix("lane-").and_then(|n| n.strip_suffix(".json")) else {
            continue;
        };
        if named.is_empty() || !named.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        let lane = LANES.iter().find(|(id, st, ..)| named == if moved { *id } else { *st });
        let key = lane.map_or(named, |l| l.2);
        let mut times: Vec<i64> = tries_in(&mark(kept.read(&state.join(&file))))
            .into_iter()
            .filter(|t| *t > now - HOURS_12)
            .collect();
        times.sort_unstable();
        most = most.max(times.len());
        if times.len() < MOST {
            continue;
        }
        let name = lane.map_or(key, |l| l.3.strip_prefix("the ").unwrap_or(l.3));
        full.push(Full {
            lane: key.to_string(),
            name: name.to_string(),
            used: times.len(),
            free: hm(times[times.len() - MOST] + HOURS_12),
            down: false,
        });
    }
    (most, full)
}
