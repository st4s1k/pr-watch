// What runs in a lane now and whether it is stuck (reader/hang.rs's rule: past three times its usual time, at least 10 min, no
// new line from the lane, no new step from the session, the Mac's sleep not counted), how a runner ended, and a release that
// failed. Pure: what is seen comes in as a Look. It was devboard/hooks/reader/lanehang.ts and
// runner/ts/trouble.ts; tests/watchstuck.rs.
use super::lanes::{lines_of, Lane};
use crate::program::PROGRAM;
use crate::control::builder::LaneBuilder;
use crate::reader::hang::{self, Note, Step};
use crate::reader::jobs::{suite_minutes, walk};
use crate::reader::lanes::{stamp_at, text};
use crate::reader::procs::{self, Proc};
use jiff::Timestamp;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static STOP: LazyLock<Regex> = LazyLock::new(|| re(r"stopping|stopped \(STOP|the queue is empty|no progress on")); // the maintainer's too
static MAINTAINERS: LazyLock<Regex> = LazyLock::new(|| re(r"stopped \(STOP|the queue is empty")); // the maintainer's stop, or the end: no trouble
static RELEASE: LazyLock<Regex> = LazyLock::new(|| re(r"^  release (v\S+) failed"));
static REPORT: LazyLock<Regex> = LazyLock::new(|| re(r"\btee (\S*pr-watch-run\.\w+\.report)\b"));
static TESTS_JOB: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"/{PROGRAM} run tests\b"))); // the tests job: its suite writes sessions/suite-<sha7>.log
static SHIP: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"/{PROGRAM} run ship ([0-9a-f]{{7,40}})\b")));
static HEALTH_CHECK: LazyLock<Regex> = LazyLock::new(|| re(r"prw-dev run health-check\b"));
static NEW_ERRORS: LazyLock<Regex> = LazyLock::new(|| re(r"^\d+ new: "));
static START: LazyLock<Regex> = LazyLock::new(|| re(r"^start: "));
static STEP: LazyLock<Regex> = LazyLock::new(|| re(r"^\d\d:\d\d "));

/// What is seen of every lane at one look: queue.log and each lane's lines, the processes and the tmux panes, whether the
/// sessions are held, the ship lock's pid and what holds it, the cargo tests lock's pid, the Mac's sleep, whether the runners
/// yield to a ticket session that waits for the Mac, when the sessions were last seen held, when each process was first seen
pub struct Seen {
    pub log: Vec<String>,
    pub own: Vec<(&'static str, Vec<String>)>,
    pub table: Vec<Proc>,
    pub panes: Vec<(String, String)>,
    pub held: bool,
    pub now: Timestamp,
    pub pid: String,
    pub lock: String,
    pub cargo: String,
    pub asleep: Vec<Note>,
    pub yields: bool,
    pub held_at: Option<Timestamp>,
    pub first_seen: HashMap<String, i64>,
}

/// What is seen of one lane. `tree`: its tmux session's processes and all under them; `their_lock`, `their_cargo`: another
/// runner holds the ship lock, the cargo tests lock (its turn); `steps`: each of its sessions' newest step, by its label;
/// `report`: when a running suite's or ship's files were last written to; `born`: when the newest process of its tree was first seen
pub struct Look<'a> {
    pub lines: &'a [String],
    pub log: &'a [String],
    pub now: Timestamp,
    pub table: &'a [Proc],
    pub tree: HashSet<String>,
    pub held: bool,
    pub their_lock: bool,
    pub their_cargo: bool,
    pub lock: &'a str,
    pub steps: HashMap<String, Option<Timestamp>>,
    pub report: Option<Timestamp>,
    pub asleep: &'a [Note],
    pub yields: bool,
    pub held_at: Option<Timestamp>,
    pub born: Option<Timestamp>,
}

fn at_ms(ms: i64) -> Option<Timestamp> {
    Timestamp::from_millisecond(ms).ok()
}

/// A session's newest step among its <answer>.live lines ("15:54 read   a.rs")
fn last_step(steps: &str, now: Timestamp) -> Option<Timestamp> {
    steps.lines().rev().filter(|l| STEP.is_match(l)).find_map(|l| hang::last_step(&l[..5], now))
}

/// What is seen of one lane: its lines, its processes, its sessions' newest steps (`steps_of`: a session's <answer>.live), the
/// newest write to its suite's or ship's files (`mtime_of`: ms since 1970), and whether another runner holds a lock (a holder
/// that is no runner's, a cut or a push by hand, may be stuck itself)
pub fn look_of<'a>(l: &Lane, s: &'a Seen, steps_of: &mut dyn FnMut(&str) -> String, mtime_of: &mut dyn FnMut(&str) -> Option<i64>) -> Look<'a> {
    let tree_of = |o: &Lane| procs::trees_in(&s.table, &s.panes, &[o.tmux]).remove(0);
    let tree = tree_of(l);
    let mut names: Vec<&str> = s.panes.iter().map(|(name, _)| name.as_str()).filter(|name| *name != l.tmux && LaneBuilder::of_tmux(name).is_some_and(|b| b.row.0 != "tools")).collect();
    names.sort();
    names.dedup();
    let others = procs::trees_in(&s.table, &s.panes, &names); // every other runner's, builders too
    let theirs = |pid: &str| !pid.is_empty() && !tree.contains(pid) && others.iter().any(|t| t.contains(pid));
    let mut steps: HashMap<String, Option<Timestamp>> = HashMap::new();
    for (answer, label) in procs::sessions_in(&s.table, &tree) {
        let step = last_step(&steps_of(&answer), s.now); // a session that works is no hang, though its lane is quiet
        let newest = hang::newest(steps.get(&label).copied().flatten(), step);
        steps.insert(label, newest);
    }
    let report = life_files(&s.table, &tree).iter().filter_map(|path| mtime_of(path)).max().and_then(at_ms);
    let born = tree.iter().filter_map(|pid| s.first_seen.get(pid)).max().and_then(|at| Timestamp::from_second(*at).ok()); // never ps's start time
    Look {
        lines: lines_of(&s.own, l.key),
        log: &s.log,
        now: s.now,
        table: &s.table,
        their_lock: theirs(&s.pid),
        their_cargo: theirs(&s.cargo),
        tree,
        held: s.held,
        lock: &s.lock,
        steps,
        report,
        asleep: &s.asleep,
        yields: s.yields,
        held_at: s.held_at,
        born,
    }
}

/// The files a running suite or ship's Tests writes to: the tests job's sessions/suite-<sha7>.log (a star for the sha), the report
/// file tests/run.sh tees a suite into, and the ship's tests logs and cargo log in its tools folder. A slow suite writes lines to
/// them all along, though its lane writes none until the end (2026-10-27: a doctor for a gap of seconds)
pub fn life_files(table: &[Proc], tree: &HashSet<String>) -> Vec<String> {
    let before = |command: &str, at: usize| command[..at].rsplit(' ').next().unwrap_or("").to_string(); // the path before it
    let mut files = vec![];
    for p in table.iter().filter(|p| tree.contains(&p.pid)) {
        if let Some(report) = REPORT.captures(&p.command) {
            files.push(report[1].to_string());
        }
        if let Some(job) = TESTS_JOB.find(&p.command).map(|m| before(&p.command, m.start())).filter(|dev| !dev.is_empty()) {
            files.push(format!("{job}/sessions/suite-*.log")); // any sha: one suite runs at a time
        }
        if let Some(ship) = SHIP.captures(&p.command) {
            let (dev, sha) = (before(&p.command, ship.get(0).map_or(0, |m| m.start())), &ship[1][..7]);
            files.extend(["", "-main"].map(|x| format!("{dev}/sessions/tests-{sha}{x}.log")));
            files.push(format!("{dev}/sessions/cargo-{sha}.log")); // the cargo check's (nextest writes nothing while it lists)
        }
    }
    files
}

/// A stage or session stuck: since when, what it usually takes, the commit its ship ships, what tells this one from the next
/// (the ship's process, a health check's, the time of its line: never a time from ps, a second off at each look) and, for a
/// Claude session, its newest step
#[derive(Clone, Debug, PartialEq)]
pub struct Stuck {
    pub stage: &'static str,
    pub since: Timestamp,
    pub usual: f64,
    pub sha: String,
    pub id: String,
    pub step: Option<Timestamp>,
}

/// A line's words, after its time
pub fn said(line: &str) -> &str {
    text(line)
}

fn is_stop(words: &str) -> bool {
    !words.starts_with(' ') && STOP.is_match(words)
}

/// The newest stop in `lines` from line `from` on: its number and line; none when there is none, or it is the maintainer's
pub fn stop_in(lines: &[String], from: usize) -> Option<(usize, String)> {
    let (n, line) = lines.iter().enumerate().skip(from).rev().find(|(_, l)| is_stop(said(l)))?;
    (!MAINTAINERS.is_match(said(line))).then(|| (n, line.clone()))
}

/// The runner said why it ended: its newest line of its own is a stop (the steps under it, indented, are no word of its: a
/// doctor's push or park after the maintainer's stop)
pub fn ended(lines: &[String]) -> bool {
    lines.iter().rev().find(|l| !said(l).starts_with(' ')).is_some_and(|top| is_stop(said(top)))
}

/// The first release that failed in `lines` from line `from` on: its number, its line and its version
pub fn release_in(lines: &[String], from: usize) -> Option<(usize, String, String)> {
    lines.iter().enumerate().skip(from).find_map(|(n, l)| RELEASE.captures(said(l)).map(|m| (n, l.clone(), m[1].to_string())))
}

/// The processes of the lane, for the doctor: pid, how long it runs, its command's start
pub fn procs_of(k: &Look) -> Vec<String> {
    let line = |p: &Proc| format!("{} · {} min · {}", p.pid, p.secs / 60, p.command.lines().next().unwrap_or("").chars().take(160).collect::<String>());
    k.table.iter().filter(|p| k.tree.contains(&p.pid)).map(line).take(30).collect()
}

/// A session opened by its last `open` line and not ended by its "<label> session: " line: since when
fn open_since(lines: &[String], open: &Regex, label: &str) -> Option<Timestamp> {
    let end = format!("  {label} session: ");
    for l in lines.iter().rev() {
        if said(l).starts_with(&end) {
            return None;
        }
        if open.is_match(said(l)) {
            return stamp_at(l);
        }
    }
    None
}

/// One that runs since a line's time; a session's with its newest step
fn from_line(stage: &'static str, since: Timestamp, usual: f64, step: Option<Timestamp>) -> Stuck {
    Stuck { stage, since, usual, sha: String::new(), id: since.as_millisecond().to_string(), step }
}

fn step_of(k: &Look, label: &str) -> Option<Timestamp> {
    k.steps.get(label).copied().flatten()
}

/// A ship's stage that runs, unless it waits on purpose (a session while held, the other runner's turn at a lock)
fn shipping(lane: &Lane, k: &Look) -> Option<Stuck> {
    let (sha, secs, pid) = procs::ship_run(k.table, &k.tree).filter(|_| lane.key != "tools")?;
    let start = hang::since(k.now, secs);
    let r = hang::ship_stage(k.lines, start, &hang::usuals(k.lines, k.log)).filter(|r| !hang::waits(r, k.held, k.their_lock, k.their_cargo))?;
    let stage = match r.step {
        Step::Check => "Check",
        Step::Tests => "Tests",
        Step::Push => "Push",
        Step::Release => "Release",
    };
    let later = if r.first { String::new() } else { format!(" {}", r.since.as_millisecond()) }; // the ship's first stage: its time is ps's
    Some(Stuck { stage, since: r.since, usual: r.usual, id: format!("{pid} {sha}{later}"), sha, step: r.session.and_then(|s| step_of(k, s)) })
}

/// Whether that command line is the health loop's check (`prw-dev run health-check`)
pub fn is_health_check(command: &str) -> bool {
    HEALTH_CHECK.is_match(command)
}

/// What runs in the lane now, each since when, with its usual minutes: a ship's stage and a build side by side
pub fn running(lane: &Lane, k: &Look) -> Vec<Stuck> {
    match lane.key {
        "health" => {
            // prw-dev run health-check, every 30 s: its process, never the file (others write it too)
            let check = k.table.iter().find(|p| k.tree.contains(&p.pid) && is_health_check(&p.command));
            check.map(|c| Stuck { stage: "health check", usual: 0.5, sha: String::new(), id: c.pid.clone(), since: hang::since(k.now, c.secs), step: None }).into_iter().collect()
        }
        "tests" => {
            let (runs, _) = walk(k.log);
            let start = runs.last().filter(|run| run.is_open()).and_then(|run| run.start);
            start.map(|at| from_line("suite", at, suite_minutes(k.log).filter(|m| *m != 0).unwrap_or(45) as f64, None)).into_iter().collect()
        }
        "errors" => {
            let since = if k.held { None } else { open_since(k.lines, &NEW_ERRORS, "triage") };
            since.map(|at| from_line("triage", at, hang::session_minutes(k.lines, "triage", 10.0), step_of(k, "triage"))).into_iter().collect()
        }
        _ => {
            let named = procs::labels(k.table); // the build session runs: live beside claude says build
            let building = k.table.iter().any(|p| k.tree.contains(&p.pid) && named.get(&p.ppid).is_some_and(|label| label == "build"));
            let since = if building && !k.held { open_since(k.lines, &START, "build") } else { None };
            let build = since.map(|at| from_line("Build", at, hang::usuals(k.lines, k.log).build, step_of(k, "build")));
            shipping(lane, k).into_iter().chain(build).collect()
        }
    }
}

/// Its newest sign of life: its lane's newest line, its session's newest step, a suite's or a ship's tests' newest report line, a
/// new process in the lane's tree (a test program), and for a Claude session the end of the last hold (the maintainer,
/// 2026-10-28: a network pause is no run time)
pub fn life_of(s: &Stuck, k: &Look) -> Option<Timestamp> {
    let when = |stages: &[&str], at: Option<Timestamp>| at.filter(|_| stages.contains(&s.stage));
    let signs = [hang::last_at(k.lines), s.step, when(&["suite", "Tests", "Push"], k.report), when(&["Push", "Check"], k.born), when(&["triage", "Build"], k.held_at)];
    signs.into_iter().flatten().max()
}

/// The lane's stage or session stuck now, none when none is: a session whose steps go on is not, nor one that only waited for
/// the Mac to wake, nor a lane that holds for a ticket session's wait for the Mac
pub fn stuck_in(lane: &Lane, k: &Look) -> Option<Stuck> {
    if k.yields {
        return None;
    }
    running(lane, k).into_iter().find(|r| hang::stuck(k.now, r.since, life_of(r, k), r.usual, k.asleep))
}
