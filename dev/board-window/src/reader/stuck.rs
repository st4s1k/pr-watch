// What is stuck, as rows (the read in Rust, part 13): a runner stopped for a reason, the tests that failed since the last good
// suite and the item's own failed tests, the bug, tests and Refactor runners stopped (red) or off with items waiting (amber), and a
// lane out of the watchdog's doctors (red only while it is down: doctors.rs). Red first, then amber. The watchdog off is no row
// here: Status's Watchdog row says it, so it is counted once. It was stuck() in devboard/hooks/reader/stuck.ts and failing() in
// lanes.ts.
use super::doctors::MOST;
use super::donegit::git;
use super::lanes::{calm, stamped};
use super::procs::{self, Proc};
use super::runner::{Runner, State};
use super::runners::own_suite;
use super::suitelog;
use super::watchdog::Watchdog;
use crate::cmds::devhome::DevHome;
use crate::control::builder::LaneBuilder;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

/// A row's weight: broken, or something that wants a look
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    #[serde(rename = "error")]
    Error,
    #[serde(rename = "warning")]
    Warning,
}

/// One stuck thing: its key (it is told once), its weight, its words and, when it has one, its time ("HH:MM")
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct StuckRow {
    pub key: String,
    pub tone: Tone,
    pub what: String,
    #[serde(default)]
    pub since: String,
}

/// What the rows are made from
pub struct Seen<'a> {
    /// The five runners, as read
    pub runners: &'a [(&'static str, Result<Runner, Error>)],
    /// How many items wait in each lane's Queue
    pub queued: &'a [(&'static str, usize)],
    /// The feature runner's own lines of queue.log
    pub lines: &'a [String],
    /// The item's own failed tests: the test and its error
    pub own_failed: &'a [(String, String)],
    pub dog: &'a Watchdog,
    /// Your Stop is on: runners off are not an alarm
    pub stop: bool,
}

/// The runners that wait for an item: lane key, name, and what they wait for
const WAITING: [(&str, &str, &str); 3] = [
    ("bugs", "the bug runner", "bug"),
    ("testfix", "the tests runner", "failing test"),
    ("refactor", "the Refactor runner", "Refactor item"),
];

/// What the feature lane's builders wait for
const FEATURE: (&str, &str, &str) = ("queue", "the runner", "feature");

fn row(key: String, tone: Tone, what: String, since: &str) -> StuckRow {
    StuckRow {
        key,
        tone,
        what,
        since: since.to_string(),
    }
}

/// The stuck rows, red first, then amber, each key once
pub fn rows(seen: &Seen) -> Vec<StuckRow> {
    let mut rows = vec![];
    let runner = |key: &str| {
        seen.runners
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, r)| r.as_ref().ok())
    };
    let stopped = |name: &str, key: &str, r: &Runner| {
        let s = r.stopped.as_ref().filter(|s| !calm(s))?;
        let why = if s.why.is_empty() {
            "see the log"
        } else {
            &s.why
        };
        Some(row(
            format!("{key}stopped:{}:{}", s.time, s.item),
            Tone::Error,
            format!("{name} stopped: {why}"),
            &s.time,
        ))
    };
    rows.extend(runner("queue").and_then(|r| stopped("runner", "", r)));
    for (test, error) in failing(seen.lines).iter().chain(seen.own_failed) {
        let short = test.rsplit('.').next().unwrap_or(test);
        rows.push(row(
            format!("failed:{test}"),
            Tone::Error,
            format!("{short} failed: {error}"),
            "",
        ));
    }
    let builders: Vec<(&'static str, String, &str, &str)> = seen
        .runners
        .iter()
        .filter_map(|(key, _)| {
            let LaneBuilder { row: lane, n } = LaneBuilder::of_key(key)?;
            let (_, name, noun) = WAITING.iter().chain([&FEATURE]).find(|w| w.0 == lane.1)?;
            Some((*key, LaneBuilder::name(name, n), lane.1, *noun))
        })
        .collect();
    let lanes = WAITING
        .iter()
        .map(|(key, name, noun)| (*key, name.to_string(), *key, *noun))
        .chain(builders);
    for (key, name, lane, noun) in lanes {
        let Some(r) = runner(key) else { continue };
        let waiting = seen
            .queued
            .iter()
            .find(|(k, _)| *k == lane)
            .map_or(0, |(_, n)| *n); // a builder waits for its lane's queue
        if let Some(red) = stopped(
            name.strip_prefix("the ").unwrap_or(&name),
            &format!("{key}-"),
            r,
        ) {
            rows.push(red);
        } else if r.state == State::Off && !seen.stop && waiting > 0 {
            let s = if waiting == 1 { "" } else { "s" };
            rows.push(row(
                format!("{key}-off"),
                Tone::Warning,
                format!("{waiting} {noun}{s} wait: {name} is not running"),
                "",
            ));
        }
    }
    for l in &seen.dog.full {
        let tone = if l.down { Tone::Error } else { Tone::Warning };
        let what = format!(
            "{}: {} of {MOST} doctors used, next free at {}",
            l.name, l.used, l.free
        );
        rows.push(row(
            format!("doctors:{}:{}", l.lane, l.free),
            tone,
            what,
            "",
        ));
    }
    let mut seen_keys = std::collections::HashSet::new();
    rows.retain(|r| seen_keys.insert(r.key.clone()));
    rows.sort_by_key(|r| r.tone != Tone::Error); // stable: errors first, the rest in the order made
    rows
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

/// What settles the failures before it: a pass, a push, a release or a park
static SETTLED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"ALL CHECKS PASSED|  [A-Za-z0-9_]{7} parses|  pushed [A-Za-z0-9_]+ to main|  released v|  parked ",
    )
});
static FAIL: LazyLock<Regex> = LazyLock::new(|| re(r"^\s+(?:FAIL|ERROR) ([A-Za-z0-9_.]+): (.*)"));

/// The tests that failed since the last good suite, from the feature runner's lines: each test with its last error (200 characters
/// at most), in the order they first failed
pub fn failing(lines: &[String]) -> Vec<(String, String)> {
    let from = lines
        .iter()
        .rposition(|l| SETTLED.is_match(l))
        .map_or(0, |i| i + 1);
    let mut found: Vec<(String, String)> = vec![];
    for l in &lines[from..] {
        let Some(m) = l
            .get(16..)
            .filter(|_| stamped(l))
            .and_then(|rest| FAIL.captures(rest))
        else {
            continue;
        };
        let error: String = m[2].chars().take(200).collect();
        match found.iter_mut().find(|(t, _)| *t == m[1]) {
            Some(known) => known.1 = error,
            None => found.push((m[1].to_string(), error)),
        }
    }
    found
}

/// The item's own failed tests while its full suite runs in the test checkout (the runner before 2026-10-06 checked with it): each
/// test and the first line of its error, from the suite log of the checkout's commit. None when no such suite runs or a part of
/// the read fails (the lane's In flight says that)
pub fn own_failed(tools: &Path, test_dir: &Path, table: &[Proc]) -> Vec<(String, String)> {
    let Ok(mine) = procs::suites_in(table, test_dir) else {
        return vec![];
    };
    if own_suite(&mine).is_none() {
        return vec![];
    }
    let Ok(sha) = git(
        test_dir,
        &["rev-parse", "--short", "HEAD"],
        "git rev-parse of the test checkout",
    ) else {
        return vec![];
    };
    let sha = sha.trim();
    failed_in(
        &DevHome::of(&tools)
            .join("sessions")
            .join(format!("suite-{}.log", &sha[..sha.len().min(7)])),
    )
}

/// The tests that failed so far in a suite log as it is written: each test (module.Class.test) and the first line of its error;
/// none when the log is not there yet
pub fn failed_in(log: &Path) -> Vec<(String, String)> {
    let Ok(log) = std::fs::read(log) else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&log);
    let lines: Vec<&str> = text.lines().collect();
    suitelog::failures(&lines, "")
        .into_iter()
        .map(|f| {
            let error = f
                .lines
                .iter()
                .find(|l| suitelog::is_error(l))
                .map_or("(no error line)", |l| l.trim());
            (f.name, error.chars().take(200).collect())
        })
        .collect()
}
