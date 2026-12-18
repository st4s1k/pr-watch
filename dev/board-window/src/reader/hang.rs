use super::buildcosts::round;
use super::lanes::{hold_wait, stamp_at, text};
use super::ship::ShipTimes;
use crate::whole::Whole;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use num_traits::ToPrimitive;
use regex::Regex;
use std::sync::LazyLock;

const TIMES: f64 = 3.0;
const LEAST: f64 = 10.0;
const AHEAD: i64 = 5 * 60;
const SYSTEMS_MINUTES: f64 = 70.0;
const LINUX_CI_MINUTES: f64 = 15.0;

static NOT_A_LANE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^.{17}(watchdog|groom|docs sweep): "));
static CHECK_FAILED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"  \w{7} (?:does not parse|fails test_docs|fails cargo|fails on \w|fails its changed files' tests)"
    )
});
static ONE_MORE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  the fix session did not finish: one more"));
static CLASHES: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  \w{7} clashes with main"));
static TESTS_RUN: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  \w{7} runs its changed files' tests"));
static SYSTEMS: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  \w{7} runs on the three systems"));
static LINUX_CI: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  \w{7} pushes to Linux CI"));
static CARGO_RUN: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  \w{7} runs cargo"));
static JOB_WAIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  waits for the runner's tests job run of"));
static ROOM_WAIT: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"  \w+ session: (?:the Claude week is at 100 %: it waits for the reset|the Claude week is full: no session takes the subscription|the usage gate has no room: the session waits|the API credit ran out: it waits for a source)"
    )
});
static TRAIN_WAIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  \w{7} waits for the merge train"));
static CHECKED_ON: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"  \w{7} passes cargo|  \w{7} on windows, linux, macos: green|  \w{7} passes its changed files' tests|  \w{7} (?:replayed over|rebased onto) main"
    )
});
static PUSH_WAIT: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"  push failed \(GitHub|the usage limit stopped the fix session")
});
static READY: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"build session: READY (\w{7})"));
static PARSED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  (\w{7}) (?:parses|does not parse)"));
static TESTED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  (\w{7}) (runs|passes|fails) its changed files' tests"));

fn secs(milliseconds: i64) -> f64 {
    milliseconds.to_f64().unwrap_or_default() / 1000.0
}

fn seconds(a: Timestamp, b: Timestamp) -> f64 {
    secs(b.as_millisecond() - a.as_millisecond())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at: i64,
    pub slept: i64,
}

impl Note {
    fn at_secs(self) -> f64 {
        self.at.to_f64().unwrap_or_default()
    }

    fn slept_secs(self) -> f64 {
        self.slept.to_f64().unwrap_or_default()
    }
}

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

fn slept_at(list: &[Note], t: f64) -> f64 {
    let Some(after) = list.iter().position(|n| n.at_secs() >= t) else {
        return list.last().map_or(0.0, |n| n.slept_secs());
    };
    if after == 0 {
        return list[0].slept_secs();
    }
    let (a, b) = (list[after - 1], list[after]);
    if b.at == a.at {
        return a.slept_secs();
    }
    a.slept_secs()
        + ((b.slept_secs() - a.slept_secs()) * (t - a.at_secs())) / (b.at_secs() - a.at_secs())
}

pub fn slept_between(list: &[Note], from: Timestamp, to: Timestamp) -> f64 {
    let slept_by = |t: Timestamp| slept_at(list, secs(t.as_millisecond()));
    let slept = slept_by(to) - slept_by(from);
    slept.min(seconds(from, to)).max(0.0) / 60.0
}

pub fn hours_minutes(minutes: f64) -> String {
    let m = Whole::unsigned(minutes.floor());
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

pub fn usually(usual: f64) -> String {
    if usual < 1.0 {
        "usually under 1 min".into()
    } else {
        format!("usually {}", hours_minutes(usual))
    }
}

pub fn last_at(lines: &[String]) -> Option<Timestamp> {
    lines
        .iter()
        .rev()
        .filter(|l| !NOT_A_LANE.is_match(l))
        .find_map(|l| stamp_at(l))
}

pub fn newest(a: Option<Timestamp>, b: Option<Timestamp>) -> Option<Timestamp> {
    a.into_iter().chain(b).max()
}

pub fn last_step(step: &str, now: Timestamp) -> Option<Timestamp> {
    let (h, m) = step.split_once(':')?;
    let time = jiff::civil::Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok()?;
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

pub fn awake(since: Timestamp, now: Timestamp, asleep: &[Note]) -> f64 {
    seconds(since, now) / 60.0 - slept_between(asleep, since, now)
}

pub fn stuck_after(usual: f64) -> f64 {
    LEAST.max(TIMES * usual)
}

pub fn stuck(
    now: Timestamp,
    since: Timestamp,
    last: Option<Timestamp>,
    usual: f64,
    asleep: &[Note],
) -> bool {
    awake(last.filter(|l| *l > since).unwrap_or(since), now, asleep) >= stuck_after(usual)
}

fn middle(xs: &[f64], none: f64) -> f64 {
    if xs.is_empty() {
        none
    } else {
        round(ShipTimes::median(&xs[xs.len().saturating_sub(10)..]), 1)
    }
}

pub(crate) fn session_minutes(lines: &[String], label: &str, none: f64) -> f64 {
    let Ok(said) = Regex::new(&format!(
        r"  {label} session: .* since (\d{{4}}-\d\d-\d\dT[\d:]+Z)"
    )) else {
        return none;
    };
    let took: Vec<f64> = lines
        .iter()
        .filter_map(|l| {
            let began: Timestamp = said.captures(l)?[1].parse().ok()?;
            Some(seconds(began, stamp_at(l)?).max(0.0) / 60.0)
        })
        .collect();
    middle(&took, none)
}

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

fn cargo_minutes(lines: &[String]) -> f64 {
    let (runs, ends) = (
        lazy_regex::regex!(r"  (\w{7}) runs cargo"),
        lazy_regex::regex!(r"  (\w{7}) (?:passes|fails) cargo"),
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

pub fn room_wait(said: &str) -> bool {
    ROOM_WAIT.is_match(said)
}

pub fn room_again(said: &str) -> bool {
    said.contains(crate::session::ROOM_AGAIN)
}

fn session_notice(rest: &str) -> bool {
    rest.ends_with("so it is skipped")
        || rest.contains("is not in agy's model list")
        || rest.contains("it goes on at once")
        || rest.starts_with("cloud ")
        || rest.ends_with("it builds on this machine")
        || rest.ends_with("starts the same: used")
}

pub fn session_end(line: &str, label: &str) -> bool {
    let prefix = format!("  {label} session: ");
    line.split_once(&prefix)
        .is_some_and(|(_, rest)| !session_notice(rest))
}

pub fn turn(l: &str) -> bool {
    l.contains(crate::ship::hold::TURN)
}

pub fn waited_at(mark: &str) -> Option<Timestamp> {
    Timestamp::from_second(mark.trim().parse().ok()?).ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usual {
    pub build: f64,
    pub check: f64,
    pub cargo: f64,
    pub tests: f64,
    pub fix: f64,
    pub push: f64,
    pub release: f64,
    pub plan: f64,
    pub review: f64,
    pub suite: f64,
    pub triage: f64,
}

impl Default for Usual {
    fn default() -> Self {
        Self {
            build: 30.0,
            check: 1.0,
            cargo: 25.0,
            tests: 5.0,
            fix: 20.0,
            push: 1.0,
            release: 5.0,
            plan: 10.0,
            review: 10.0,
            suite: 45.0,
            triage: 10.0,
        }
    }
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
        plan: session_minutes(lines, "plan", 10.0),
        review: session_minutes(lines, "review", 10.0),
        suite: crate::reader::jobs::suite_minutes(all)
            .filter(|m| *m != 0)
            .and_then(|m| m.to_f64())
            .unwrap_or(45.0),
        triage: session_minutes(lines, "triage", 10.0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Check,
    Tests,
    Push,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Running {
    pub step: Step,
    pub since: Timestamp,
    pub usual: f64,
    pub session: Option<&'static str>,
    pub waiting: Waiting,
    pub train: bool,
    pub first: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Waiting {
    pub queued: bool,
    pub told: bool,
    pub room: bool,
}

impl Running {
    fn marked(mut self, mark: impl FnOnce(&mut Waiting)) -> Self {
        mark(&mut self.waiting);
        self
    }

    fn resumed(self, at: Timestamp, mark: impl FnOnce(&mut Waiting)) -> Self {
        Self {
            since: at,
            first: false,
            ..self.marked(mark)
        }
    }
}

pub fn ship_stage(lines: &[String], start: Timestamp, u: &Usual) -> Option<Running> {
    let from = start.as_millisecond().div_euclid(60_000) * 60_000;
    let mut r = Some(Running {
        step: Step::Check,
        since: start,
        usual: u.check,
        session: None,
        waiting: Waiting::default(),
        train: false,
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
                waiting: Waiting::default(),
                train: false,
                first: false,
            })
        };
        if CHECK_FAILED.is_match(l) || ONE_MORE.is_match(l) {
            r = now(Step::Check, u.fix, Some("fix"));
        } else if room_wait(l) {
            r = r.map(|x| x.marked(|w| w.room = true));
        } else if room_again(l) {
            r = r.map(|x| x.resumed(at, |w| w.room = false));
        } else if session_end(l, "fix") {
            r = now(Step::Check, u.check, None);
        } else if CLASHES.is_match(l) {
            r = now(Step::Push, u.fix, Some("rebase"));
        } else if TESTS_RUN.is_match(l) {
            r = now(Step::Tests, u.tests, None);
        } else if SYSTEMS.is_match(l) {
            r = now(Step::Check, SYSTEMS_MINUTES, None);
        } else if LINUX_CI.is_match(l) {
            r = now(Step::Check, LINUX_CI_MINUTES, None);
        } else if CARGO_RUN.is_match(l) {
            r = now(Step::Check, u.cargo, None);
        } else if JOB_WAIT.is_match(l) || l.contains(crate::buildsdisk::COMPACT_WAIT) {
            r = r.map(|x| x.marked(|w| w.told = true));
        } else if TRAIN_WAIT.is_match(l) {
            if let Some(x) = r.as_mut() {
                x.train = true;
            }
        } else if hold_wait(l) {
            r = r.map(|x| x.marked(|w| w.queued = true));
        } else if turn(l) {
            r = r.map(|x| x.resumed(at, |w| (w.queued, w.told) = (false, false)));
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

pub fn waits(r: &Running, held: bool, theirs: bool, cargo: bool) -> bool {
    (r.session.is_some() && held) || lock_waits(r, theirs, cargo) || r.waiting.room
}

pub fn lock_waits(r: &Running, theirs: bool, cargo: bool) -> bool {
    (theirs && (r.step != Step::Check || r.train)) || (r.waiting.queued && cargo) || r.waiting.told
}

pub fn gave_up(log: &[String], name: &str) -> bool {
    let Ok(said) = Regex::new(&format!(
        r"watchdog: {} \w+ (un)?stuck",
        regex::escape(name)
    )) else {
        return false;
    };
    log.iter()
        .rev()
        .find(|l| said.is_match(text(l)) || said.is_match(l))
        .is_some_and(|l| l.contains("left for the maintainer"))
}

pub fn since(now: Timestamp, secs: u64) -> Timestamp {
    now - SignedDuration::from_secs(i64::try_from(secs).unwrap_or(0))
}
