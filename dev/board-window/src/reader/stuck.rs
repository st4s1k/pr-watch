use super::doctors::{LANES, MOST};
use super::donegit::git;
use super::flight::hm;
use super::holds::By;
use super::holds::Holds;
use super::lanes::{calm, stamped};
use super::procs::{self, Proc};
use super::runner::{Runner, State};
use super::runners::own_suite;
use super::shipping::StageState;
use super::stages::Stage;
use super::suitelog;
use super::watchdog::Watchdog;
use crate::cmds::devhome::DevHome;
use crate::cmds::targetsweep::{COMPACT_FAILED, NET_FAILED};
use crate::control::worker::LaneWorker;
use crate::ship::pictures::PICTURES_FAILED;
use crate::watchdog::pressure::PROC_WHY;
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
    #[serde(default)]
    pub lane: String,
}

impl StuckRow {
    fn on(mut self, lane: &str) -> StuckRow {
        self.lane = lane.to_string();
        self
    }

    pub fn reason(&self) -> String {
        let said = self.what.split_once(": ").map_or(&*self.what, |(_, r)| r);
        if self.key.starts_with("doctors:") {
            format!("{said} · left for you")
        } else {
            said.to_string()
        }
    }
}

pub fn of_lane<'a>(rows: &'a [StuckRow], key: &str) -> Option<&'a StuckRow> {
    rows.iter().find(|r| r.lane == key)
}

pub fn on_stages(stages: &[Stage], row: Option<&StuckRow>) -> Vec<Stage> {
    let mut all = stages.to_vec();
    let Some(row) = row.filter(|_| all.iter().all(|s| !s.stuck)) else {
        return all;
    };
    let running = |s: &&mut Stage| matches!(s.state, StageState::Running | StageState::Held);
    if let Some(stage) = all.iter_mut().find(running) {
        stage.stuck = true;
        stage.detail = row.reason();
    }
    all
}

pub struct Seen<'a> {
    pub runners: &'a [(&'static str, Result<Runner, Error>)],
    pub queued: &'a [(&'static str, usize)],
    pub lines: &'a [String],
    pub own_failed: &'a [(String, String)],
    pub dog: &'a Watchdog,
    pub stop: bool,
    pub held: &'a Holds,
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
        lane: String::new(),
    }
}

const FAILED_MARKS: [(&str, &str, &str); 3] = [
    (NET_FAILED, "net-failed", "target-sweep net failed"),
    (
        COMPACT_FAILED,
        "compact-failed",
        "builds disk not compacted",
    ),
    (
        PICTURES_FAILED,
        "docs-pictures-failed",
        "docs pictures not redrawn",
    ),
];

pub fn crowded(held: &Holds) -> Option<StuckRow> {
    let pause = held.pause.as_ref().filter(|p| p.by == By::Watchdog)?;
    Some(row(
        "process-count".to_string(),
        Tone::Error,
        format!("{PROC_WHY}: runners are paused until it is below 50 %"),
        &pause.since.clone().unwrap_or_default(),
    ))
}

pub fn failed_marks(state: &Path) -> Vec<StuckRow> {
    FAILED_MARKS
        .iter()
        .filter_map(|(file, key, words)| failed_mark(&state.join(file), key, words))
        .collect()
}

fn failed_mark(file: &Path, key: &str, words: &str) -> Option<StuckRow> {
    let why = std::fs::read_to_string(file).ok()?;
    let since = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
    let since = jiff::Timestamp::try_from(since).ok()?;
    Some(row(
        key.to_string(),
        Tone::Error,
        format!("{words}: {}", why.trim()),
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
    let stopped = |name: &str, key: &str, lane: &str, r: &Runner| {
        let s = r.stopped.as_ref().filter(|s| !calm(s))?;
        let why = if s.why.is_empty() {
            "see the log"
        } else {
            &s.why
        };
        Some(
            row(
                format!("{key}stopped:{}:{}", s.time, s.item),
                Tone::Error,
                format!("{name} stopped: {why}"),
                &s.time,
            )
            .on(lane),
        )
    };
    if seen.held.by_you("queue").is_none() {
        rows.extend(runner("queue").and_then(|r| stopped("runner", "", "queue", r)));
    }
    for (test, error) in failing(seen.lines).iter().chain(seen.own_failed) {
        let short = test.rsplit('.').next().unwrap_or(test);
        rows.push(row(
            format!("failed:{test}"),
            Tone::Error,
            format!("{short} failed: {error}"),
            "",
        ));
    }
    let workers: Vec<(&'static str, String, &str, &str)> = seen
        .runners
        .iter()
        .filter_map(|(key, _)| {
            let LaneWorker { row: lane, n } = LaneWorker::of_key(key)?;
            let (_, name, noun) = WAITING.iter().chain([&FEATURE]).find(|w| w.0 == lane.1)?;
            Some((*key, LaneWorker::name(name, n), lane.1, *noun))
        })
        .collect();
    let lanes = WAITING
        .iter()
        .map(|(key, name, noun)| (*key, name.to_string(), *key, *noun))
        .chain(workers);
    for (key, name, lane, noun) in lanes {
        let Some(r) = runner(key) else { continue };
        let base = LaneWorker::of_key(key).map_or(key, |w| w.row.1);
        if seen.held.by_you(base).is_some() {
            continue;
        }
        let waiting = seen
            .queued
            .iter()
            .find(|(k, _)| *k == lane)
            .map_or(0, |(_, n)| *n);
        if let Some(red) = stopped(
            name.strip_prefix("the ").unwrap_or(&name),
            &format!("{key}-"),
            key,
            r,
        ) {
            rows.push(red);
        } else if r.state == State::Off && !seen.stop && !seen.held.restarting(base) && waiting > 0
        {
            let s = if waiting == 1 { "" } else { "s" };
            rows.push(
                row(
                    format!("{key}-off"),
                    Tone::Warning,
                    format!("{waiting} {noun}{s} wait: {name} is not running"),
                    "",
                )
                .on(key),
            );
        }
    }
    for l in &seen.dog.full {
        let tone = if l.down { Tone::Error } else { Tone::Warning };
        let what = format!(
            "{}: {} of {MOST} doctors used, next free at {}",
            l.name, l.used, l.free
        );
        let board = if l.down {
            LANES.iter().find(|x| x.2 == l.lane).map_or("", |x| x.1)
        } else {
            ""
        };
        rows.push(row(format!("doctors:{}:{}", l.lane, l.free), tone, what, "").on(board));
    }
    let mut seen_keys = std::collections::HashSet::new();
    rows.retain(|r| seen_keys.insert(r.key.clone()));
    rows.sort_by_key(|r| r.tone != Tone::Error);
    rows
}

static SETTLED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"ALL CHECKS PASSED|  [A-Za-z0-9_]{7} parses|  pushed [A-Za-z0-9_]+ to main|  released v|  parked "
    )
});
static FAIL: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^\s+(?:FAIL|ERROR) ([A-Za-z0-9_.]+): (.*)"));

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
