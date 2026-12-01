use super::doctors::MOST;
use super::donegit::git;
use super::flight::hm;
use super::lanes::{calm, stamped};
use super::procs::{self, Proc};
use super::runner::{Runner, State};
use super::runners::own_suite;
use super::suitelog;
use super::watchdog::Watchdog;
use crate::cmds::devhome::DevHome;
use crate::cmds::targetsweep::NET_FAILED;
use crate::control::builder::LaneBuilder;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    #[serde(rename = "error")]
    Error,
    #[serde(rename = "warning")]
    Warning,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct StuckRow {
    pub key: String,
    pub tone: Tone,
    pub what: String,
    #[serde(default)]
    pub since: String,
}

pub struct Seen<'a> {
    pub runners: &'a [(&'static str, Result<Runner, Error>)],
    pub queued: &'a [(&'static str, usize)],
    pub lines: &'a [String],
    pub own_failed: &'a [(String, String)],
    pub dog: &'a Watchdog,
    pub stop: bool,
}

const WAITING: [(&str, &str, &str); 3] = [
    ("bugs", "the bug runner", "bug"),
    ("testfix", "the tests runner", "failing test"),
    ("refactor", "the Refactor runner", "Refactor item"),
];

const FEATURE: (&str, &str, &str) = ("queue", "the runner", "feature");

fn row(key: String, tone: Tone, what: String, since: &str) -> StuckRow {
    StuckRow {
        key,
        tone,
        what,
        since: since.to_string(),
    }
}

pub fn net_failed(state: &Path) -> Option<StuckRow> {
    let file = state.join(NET_FAILED);
    let why = std::fs::read_to_string(&file).ok()?;
    let since = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
    let since = jiff::Timestamp::try_from(since).ok()?;
    Some(row(
        "net-failed".to_string(),
        Tone::Error,
        format!("target-sweep net failed: {}", why.trim()),
        &hm(since),
    ))
}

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
            .map_or(0, |(_, n)| *n);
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
    rows.sort_by_key(|r| r.tone != Tone::Error);
    rows
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static SETTLED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"ALL CHECKS PASSED|  [A-Za-z0-9_]{7} parses|  pushed [A-Za-z0-9_]+ to main|  released v|  parked ",
    )
});
static FAIL: LazyLock<Regex> = LazyLock::new(|| re(r"^\s+(?:FAIL|ERROR) ([A-Za-z0-9_.]+): (.*)"));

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
        &DevHome::of(tools)
            .join("sessions")
            .join(format!("suite-{}.log", &sha[..sha.len().min(7)])),
    )
}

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
