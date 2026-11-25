// The watchdog's doctors, from the lanes' files (part 3 of the item): the most any lane used in 12 h, and each lane that
// used all 3. It was doctors() in devboard/hooks/reader/doctors.ts. Whether a full lane is down: down() (part 13), the cheap
// form of node's down(): what the window has read already of the runner (it stopped for a fault, ended with no word, or a stage
// is stuck), a loop's empty tmux session.
use super::flight::InFlight;
use super::holds::{By, Holds};
use super::lanes::calm;
use super::procs::{self, Proc};
use super::runner::{Runner, State};
use super::runners::planned;
use super::Kept;
use crate::Error;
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

/// The lanes table's columns the doctors need: id, state name, session (the watchdog's key), label, tmux session, short name.
/// The first five are the runners
pub(crate) const LANES: [(&str, &str, &str, &str, &str, &str); 8] = [
    (
        "app",
        "queue",
        "runner",
        "the runner",
        "pr-watch-queue",
        "Features",
    ),
    (
        "bugs",
        "bugs",
        "bugs",
        "the bug runner",
        "pr-watch-bugs",
        "Bugs",
    ),
    (
        "tests",
        "testfix",
        "testfix",
        "the tests runner",
        "pr-watch-testfix",
        "Tests",
    ),
    (
        "tools",
        "tools",
        "tools",
        "the tools runner",
        "pr-watch-tools-runner",
        "Tools",
    ),
    (
        "refactor",
        "refactor",
        "refactor",
        "the Refactor runner",
        "pr-watch-refactor",
        "Refactor",
    ),
    (
        "suite",
        "tests",
        "tests",
        "the tests job",
        "pr-watch-tests",
        "Tests job",
    ),
    (
        "errors",
        "errors",
        "errors",
        "the errors loop",
        "pr-watch-errors",
        "Errors loop",
    ),
    (
        "health",
        "health",
        "health",
        "the health loop",
        "pr-watch-health",
        "Health loop",
    ),
];
pub(crate) const RUNNERS: usize = 5;

/// The times in a tries mark's text: the numbers in it, in seconds since 1970
pub(crate) fn tries_in(text: &str) -> Vec<i64> {
    text.split_whitespace()
        .filter(|t| t.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|t| t.parse().ok())
        .collect()
}

/// Those in the 12 h before `now` (seconds since 1970), oldest first: the ones that count against a lane's 3
pub(crate) fn recent_tries(text: &str, now: i64) -> Vec<i64> {
    let mut times: Vec<i64> = tries_in(text)
        .into_iter()
        .filter(|t| *t > now - HOURS_12)
        .collect();
    times.sort_unstable();
    times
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
    at.to_zoned(jiff::tz::TimeZone::system())
        .strftime("%H:%M")
        .to_string()
}

/// The watchdog's `doctors`, `full` and each lane's count as of `now` (seconds since 1970)
pub fn read(kept: &mut Kept, state: &Path, now: i64) -> (usize, Vec<Full>, Vec<(String, usize)>) {
    let moved = kept.read(&state.join(".lane-ids")).is_some(); // the files are named by the ids
    let mut names: Vec<String> = std::fs::read_dir(state)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let (mut most, mut full) = (0, Vec::new());
    let mut each: Vec<(String, usize)> = LANES.iter().map(|l| (l.5.to_string(), 0)).collect();
    for file in names {
        let Some(named) = file
            .strip_prefix("lane-")
            .and_then(|n| n.strip_suffix(".json"))
        else {
            continue;
        };
        if named.is_empty()
            || !named
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            continue;
        }
        let lane = LANES
            .iter()
            .find(|(id, st, ..)| named == if moved { *id } else { *st });
        let key = lane.map_or(named, |l| l.2);
        let times = recent_tries(&mark(kept.read(&state.join(&file))), now);
        if let Some(l) = lane {
            if let Some(slot) = each.iter_mut().find(|(name, _)| name == l.5) {
                slot.1 = times.len();
            }
        }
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
    (most, full, each)
}

/// What `down` needs besides the lanes: the runners and the lanes' In flight as read, the holds, the process table and tmux panes
pub struct Down<'a> {
    pub runners: &'a [(&'static str, Result<Runner, Error>)],
    pub flights: &'a [(&'static str, Result<InFlight, Error>)],
    pub held: &'a Holds,
    pub table: &'a Result<Vec<Proc>, Error>,
    pub panes: &'a [(String, String)],
    pub state: &'a Path,
    pub now: Timestamp,
}

/// Each lane that used all its doctors is down as the watchdog would see it: a runner stopped for a fault (its stop is no
/// "queue is empty" and no STOP of yours), ended with no word of its own, or with a stage stuck; a loop whose tmux session has
/// nothing running. Neither in a planned restart, nor while your Stop is on, nor a runner you paused (the top Pause or its own),
/// nor a lane you switched off
pub fn down(full: &mut [Full], d: &Down) {
    if d.held.stop.is_some() {
        return;
    }
    for x in full.iter_mut() {
        let Some(at) = LANES.iter().position(|l| l.2 == x.lane) else {
            continue;
        };
        let (_, state_name, _, _, tmux, _) = LANES[at];
        let top = at < RUNNERS && d.held.pause.as_ref().is_some_and(|p| p.by == By::You);
        let off = d.held.off.iter().any(|o| o == LANES[at].0);
        if planned(d.state, tmux, d.now.into())
            || top
            || off
            || d.held.lanes.contains_key(state_name)
        {
            continue;
        }
        x.down = if at < RUNNERS {
            runner_down(d, state_name)
        } else {
            loop_down(d, tmux)
        };
    }
}

fn runner_down(d: &Down, key: &str) -> bool {
    let gone = |r: &Runner| match &r.stopped {
        Some(s) => !calm(s),
        None => r.state == State::Off, // not running, and no stop line of its own: it ended without a word
    };
    let stopped = d
        .runners
        .iter()
        .find(|(k, _)| *k == key)
        .and_then(|(_, r)| r.as_ref().ok())
        .is_some_and(gone);
    let flight = d
        .flights
        .iter()
        .find(|(k, _)| *k == key)
        .and_then(|(_, f)| f.as_ref().ok());
    stopped || matches!(flight, Some(InFlight::Item(f)) if f.stages.iter().any(|s| s.stuck))
}

/// A loop is gone when nothing runs under its tmux session; with no process table there is no telling
fn loop_down(d: &Down, tmux: &str) -> bool {
    let Ok(table) = d.table else { return false };
    let tree = &procs::trees_in(table, d.panes, &[tmux])[0];
    tree.is_empty()
}
