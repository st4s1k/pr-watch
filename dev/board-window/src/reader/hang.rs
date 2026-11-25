// When a stage is stuck, and the facts the rule reads. The maintainer, 2026-10-08: "yes" to a step far
// past its usual time showing as stuck. A stage is stuck when it runs past three times its usual time, at least 10 min, and
// its lane wrote no line for that long either, nor its Claude session a step in its <answer>.live; the Mac's sleep is no run
// time (the watchdog notes it in state/.mac-sleep at each look). What each stage usually takes comes from the lane's lines in
// queue.log. The devboard and the watchdog (watchdog/look.rs) read this one rule. It was devboard/hooks/reader/hang.ts,
// stuckstage.ts and sleep.ts.
use super::buildcosts::round;
use super::lanes::{stamp_at, text};
use super::ship::ShipTimes;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use regex::Regex;
use std::sync::LazyLock;

/// Past three times its usual time ...
const TIMES: f64 = 3.0;
/// ... and at least 10 min
const LEAST: f64 = 10.0;
/// A step up to 5 min after now is today's, written as it was read
const AHEAD: i64 = 5 * 60;
/// The run on the three systems: 60 min at most, and its reading
const SYSTEMS_MINUTES: f64 = 70.0;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static NOT_A_LANE: LazyLock<Regex> = LazyLock::new(|| re(r"^.{17}(watchdog|groom|docs sweep): "));
static CHECK_FAILED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"  \w{7} (?:does not parse|fails test_docs|fails cargo|fails on \w|fails its changed files' tests)",
    )
});
static ONE_MORE: LazyLock<Regex> =
    LazyLock::new(|| re(r"  the fix session did not finish: one more"));
static CLASHES: LazyLock<Regex> = LazyLock::new(|| re(r"  \w{7} clashes with main"));
static TESTS_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"  \w{7} runs its changed files' tests"));
static SYSTEMS: LazyLock<Regex> = LazyLock::new(|| re(r"  \w{7} runs on the three systems"));
static CARGO_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"  \w{7} runs cargo"));
static CARGO_WAIT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"  waits for the (?:\w+ )?runner's (?:cargo tests|devboard window tests|release suite)")
});
static JOB_WAIT: LazyLock<Regex> =
    LazyLock::new(|| re(r"  waits for the runner's tests job run of")); // the tests job runs the suite: it ends by itself
static CHECKED_ON: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"  \w{7} parses|  \w{7} passes cargo|  \w{7} on windows, linux, macos: green|  \w{7} passes its changed files' tests|  \w{7} replayed over main",
    )
});
static PUSH_WAIT: LazyLock<Regex> =
    LazyLock::new(|| re(r"  push failed \(GitHub|the usage limit stopped the fix session"));
static READY: LazyLock<Regex> = LazyLock::new(|| re(r"build session: READY (\w{7})"));
static PARSED: LazyLock<Regex> = LazyLock::new(|| re(r"  (\w{7}) (?:parses|does not parse)"));
static TESTED: LazyLock<Regex> =
    LazyLock::new(|| re(r"  (\w{7}) (runs|passes|fails) its changed files' tests"));

fn seconds(a: Timestamp, b: Timestamp) -> f64 {
    (b.as_millisecond() - a.as_millisecond()) as f64 / 1000.0
}

// ---- the Mac's sleep: state/.mac-sleep, a line a look, "<seconds since 1970> <seconds slept since the Mac started>"

/// One note of the watchdog: when, and how many seconds the Mac had slept since it started
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at: i64,
    pub slept: i64,
}

/// The notes in the file's text, oldest first; a line that is no note is left out
pub fn notes(text: &str) -> Vec<Note> {
    let note = |l: &str| {
        let (at, slept) = l.trim().split_once(' ')?;
        Some(Note {
            at: at.parse().ok()?,
            slept: slept.parse().ok()?,
        })
    };
    text.lines().filter_map(note).collect()
}

/// The seconds slept since the Mac started, at time `t` (seconds since 1970): spread evenly between the two notes around it;
/// the first note's before them all, the last one's after them
fn slept_at(list: &[Note], t: f64) -> f64 {
    let Some(after) = list.iter().position(|n| n.at as f64 >= t) else {
        return list.last().map_or(0.0, |n| n.slept as f64);
    };
    if after == 0 {
        return list[0].slept as f64;
    }
    let (a, b) = (list[after - 1], list[after]);
    if b.at == a.at {
        return a.slept as f64; // two notes of one second: nothing to spread
    }
    a.slept as f64 + ((b.slept - a.slept) as f64 * (t - a.at as f64)) / (b.at - a.at) as f64
}

/// The minutes the Mac slept from `from` to `to`, never more than the time between them
pub fn slept_between(list: &[Note], from: Timestamp, to: Timestamp) -> f64 {
    let secs = |t: Timestamp| t.as_millisecond() as f64 / 1000.0;
    let slept = slept_at(list, secs(to)) - slept_at(list, secs(from));
    slept.min(seconds(from, to)).max(0.0) / 60.0
}

// ---- words

/// A time in hours and minutes: "52 min", "3 h 52 min", "4 h"
pub fn hours_minutes(minutes: f64) -> String {
    let m = minutes.max(0.0).floor() as u64;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// What a stage usually takes, in words: "usually under 1 min", "usually 4 min"
pub fn usually(usual: f64) -> String {
    if usual < 1.0 {
        "usually under 1 min".into()
    } else {
        format!("usually {}", hours_minutes(usual))
    }
}

// ---- signs of life

/// The time of a lane's newest line, none when it has none (the watchdog's, the groom's and the docs sweep's lines are no
/// lane's)
pub fn last_at(lines: &[String]) -> Option<Timestamp> {
    lines
        .iter()
        .rev()
        .filter(|l| !NOT_A_LANE.is_match(l))
        .find_map(|l| stamp_at(l))
}

/// The newer of two signs of life
pub fn newest(a: Option<Timestamp>, b: Option<Timestamp>) -> Option<Timestamp> {
    a.into_iter().chain(b).max()
}

/// A session's newest step ("15:54", as live writes it): that time today, or yesterday when it is over 5 min later than `now`
/// (a step written while the read ran is today's); none when it has none
pub fn last_step(step: &str, now: Timestamp) -> Option<Timestamp> {
    let (h, m) = step.split_once(':')?;
    let time = jiff::civil::Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok()?; // "75:10" is no time: no sign of life
    let zone = TimeZone::system();
    let day = now.to_zoned(zone.clone()).date();
    let at = |date: jiff::civil::Date| {
        date.to_datetime(time)
            .to_zoned(zone.clone())
            .ok()
            .map(|z| z.timestamp())
    };
    let today = at(day)?;
    if today.as_second() > now.as_second() + AHEAD {
        at(day.yesterday().ok()?)
    } else {
        Some(today)
    }
}

/// The minutes from `since` to `now` the Mac was awake (`asleep`: the watchdog's notes of its sleep)
pub fn awake(since: Timestamp, now: Timestamp, asleep: &[Note]) -> f64 {
    seconds(since, now) / 60.0 - slept_between(asleep, since, now)
}

/// Minutes after which a stage that usually takes `usual` minutes is stuck
pub fn stuck_after(usual: f64) -> f64 {
    LEAST.max(TIMES * usual)
}

/// Stuck: running since `since` past its usual time, quiet as long: no new line from its lane, no new step from its session
/// (its newest sign of life at `last`). The Mac's sleep in that time does not count
pub fn stuck(
    now: Timestamp,
    since: Timestamp,
    last: Option<Timestamp>,
    usual: f64,
    asleep: &[Note],
) -> bool {
    awake(last.filter(|l| *l > since).unwrap_or(since), now, asleep) >= stuck_after(usual)
}

// ---- what each stage usually takes

/// The middle of the last 10, to a tenth; `none` for no value
fn middle(xs: &[f64], none: f64) -> f64 {
    if xs.is_empty() {
        none
    } else {
        round(ShipTimes::median(&xs[xs.len().saturating_sub(10)..]), 1)
    }
}

/// The usual minutes of one kind of session (build, fix, triage) in a lane's lines: its start ("since ...Z" in its line) to
/// its end line; `none` when it never ran
pub(crate) fn session_minutes(lines: &[String], label: &str, none: f64) -> f64 {
    let said = re(&format!(
        r"  {label} session: .* since (\d{{4}}-\d\d-\d\dT[\d:]+Z)"
    ));
    let took: Vec<f64> = lines
        .iter()
        .filter_map(|l| {
            let began: Timestamp = said.captures(l)?[1].parse().ok()?;
            Some(seconds(began, stamp_at(l)?).max(0.0) / 60.0)
        })
        .collect();
    middle(&took, none)
}

/// The usual minutes of a ship's check: its build's READY to its "parses" line (under 1 min, as a rule)
fn check_minutes(lines: &[String]) -> f64 {
    let mut ready: Vec<(String, Timestamp)> = vec![];
    let mut took = vec![];
    for l in lines {
        let Some(at) = stamp_at(l) else { continue };
        if let Some(r) = READY.captures(l) {
            ready.push((r[1].to_string(), at));
        } else if let Some(p) = PARSED.captures(l) {
            if let Some((_, was)) = ready.iter().rev().find(|(sha, _)| *sha == p[1]) {
                took.push(seconds(*was, at) / 60.0);
            }
        }
    }
    middle(&took, 1.0)
}

/// The usual minutes of a ship's cargo tests: their "runs cargo" line to their "passes cargo" or "fails cargo" line (25 min
/// when none ran)
fn cargo_minutes(lines: &[String]) -> f64 {
    let (runs, ends) = (
        re(r"  (\w{7}) runs cargo"),
        re(r"  (\w{7}) (?:passes|fails) cargo"),
    );
    let mut began: Vec<(String, Timestamp)> = vec![];
    let mut took = vec![];
    for l in lines {
        let Some(at) = stamp_at(l) else { continue };
        if let Some(m) = runs.captures(l) {
            began.push((m[1].to_string(), at));
        } else if let Some(m) = ends.captures(l) {
            if let Some((_, was)) = began.iter().rev().find(|(sha, _)| *sha == m[1]) {
                took.push(seconds(*was, at) / 60.0);
            }
        }
    }
    middle(&took, 25.0)
}

/// The usual minutes of a ship's changed-file tests: their "runs" line to their "passes" or "fails" line (5 min when none ran)
fn tests_minutes(lines: &[String]) -> f64 {
    let mut began: Vec<(String, Timestamp)> = vec![];
    let mut took = vec![];
    for l in lines {
        let (Some(at), Some(m)) = (stamp_at(l), TESTED.captures(l)) else {
            continue;
        };
        if &m[2] == "runs" {
            began.push((m[1].to_string(), at));
        } else if let Some((_, was)) = began.iter().rev().find(|(sha, _)| *sha == m[1]) {
            took.push(seconds(*was, at) / 60.0);
        }
    }
    middle(&took, 5.0)
}

/// What each stage of a lane usually takes, in minutes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usual {
    pub build: f64,
    pub check: f64,
    pub cargo: f64,
    pub tests: f64,
    pub fix: f64,
    pub push: f64,
    pub release: f64,
}

pub fn usuals(lines: &[String], all: &[String]) -> Usual {
    let (push, release) = ShipTimes(lines).medians(all);
    Usual {
        build: ShipTimes(lines)
            .build_minutes()
            .filter(|m| *m != 0.0)
            .unwrap_or(30.0),
        check: check_minutes(lines),
        cargo: cargo_minutes(lines),
        tests: tests_minutes(lines),
        fix: session_minutes(lines, "fix", 20.0),
        push,
        release,
    }
}

// ---- the stage of a ship that runs

/// A ship's step
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Check,
    Tests,
    Push,
    Release,
}

/// A ship's stage: since when, its usual minutes, the Claude session it is (a fix, a rebase: it waits while the sessions are
/// held; its steps are its signs of life)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Running {
    pub step: Step,
    pub since: Timestamp,
    pub usual: f64,
    pub session: Option<&'static str>,
    /// Its newest line says it waits in line for another runner's cargo or devboard window tests
    pub queued: bool,
    /// Its newest line says it waits for the tests job's run (a wait on purpose, whoever holds the cargo lock)
    pub job: bool,
    /// It began with the ship itself: its time is ps's, a second off at each look
    pub first: bool,
}

/// The stage a ship that runs since `start` is in, from its lane's lines since then: its check (a fix session after a check
/// that failed), its changed files' tests (the Push starts when they end), its push (a rebase session after a clash), its
/// release; none while it waits on purpose (GitHub not reachable, the usage limit)
pub fn ship_stage(lines: &[String], start: Timestamp, u: &Usual) -> Option<Running> {
    let from = start.as_millisecond().div_euclid(60_000) * 60_000; // the log's times are whole minutes
    let mut r = Some(Running {
        step: Step::Check,
        since: start,
        usual: u.check,
        session: None,
        queued: false,
        job: false,
        first: true,
    });
    for l in lines {
        let Some(at) = stamp_at(l).filter(|t| t.as_millisecond() >= from) else {
            continue;
        };
        let now = |step, usual, session| {
            Some(Running {
                step,
                since: at,
                usual,
                session,
                queued: false,
                job: false,
                first: false,
            })
        };
        if CHECK_FAILED.is_match(l) || ONE_MORE.is_match(l) {
            r = now(Step::Check, u.fix, Some("fix")); // a check that failed, or the next fix session
        } else if l.contains("  fix session: ") {
            r = now(Step::Check, u.check, None);
        } else if CLASHES.is_match(l) {
            r = now(Step::Push, u.fix, Some("rebase"));
        } else if TESTS_RUN.is_match(l) {
            r = now(Step::Tests, u.tests, None);
        } else if SYSTEMS.is_match(l) {
            r = now(Step::Check, SYSTEMS_MINUTES, None);
        } else if CARGO_RUN.is_match(l) {
            r = now(Step::Check, u.cargo, None);
        } else if CARGO_WAIT.is_match(l) {
            r = r.map(|x| Running { queued: true, ..x });
        } else if JOB_WAIT.is_match(l) {
            r = r.map(|x| Running { job: true, ..x });
        } else if CHECKED_ON.is_match(l) {
            r = now(Step::Push, u.push, None);
        } else if ShipTimes::pushed_sha(l).is_some() {
            r = now(Step::Release, u.release, None);
        } else if PUSH_WAIT.is_match(l) {
            r = None;
        }
    }
    r
}

/// A ship's stage that waits on purpose, not stuck: a Claude session while the sessions are held (a Pause, the network down),
/// a push or a release while another process holds the ship lock (`theirs`), a line for the cargo tests lock while the other
/// runner holds it (`cargo`)
pub fn waits(r: &Running, held: bool, theirs: bool, cargo: bool) -> bool {
    (r.session.is_some() && held)
        || (theirs && r.step != Step::Check)
        || (r.queued && cargo)
        || r.job
}

/// The watchdog gave up on that lane's stuck stage: its newest stuck line says "left for the maintainer". `name`: the lane as
/// the watchdog names it ("the bug runner")
pub fn gave_up(log: &[String], name: &str) -> bool {
    let said = re(&format!(
        r"watchdog: {} \w+ (un)?stuck",
        regex::escape(name)
    ));
    log.iter()
        .rev()
        .find(|l| said.is_match(text(l)) || said.is_match(l))
        .is_some_and(|l| l.contains("left for the maintainer"))
}

/// A duration as the sums of this file take it: whole seconds
pub fn since(now: Timestamp, secs: u64) -> Timestamp {
    now - SignedDuration::from_secs(i64::try_from(secs).unwrap_or(0))
}
