use super::lanes::{stamp_at, text};
use super::prices::Prices;
use super::ship::ShipTimes;
use super::Kept;
use crate::whole::Whole;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use num_traits::ToPrimitive;

const TIMES: f64 = 3.0;
const LEAST: f64 = 10.0;
const AHEAD: i64 = 5 * 60;

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn sha7_after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let (_, rest) = line.split_once(marker)?;
    (rest.len() >= 7
        && rest.is_char_boundary(7)
        && rest.as_bytes()[..7].iter().all(|b| is_word_byte(*b)))
    .then(|| &rest[..7])
}

fn sha7_before<'a>(
    line: &'a str,
    prefixes: &[&'static str],
    tail_end: &str,
) -> Option<(&'a str, &'static str)> {
    let mut rest = line;
    while let Some(pos) = rest.find("  ") {
        let after = &rest[pos + 2..];
        if after.len() >= 7
            && after.is_char_boundary(7)
            && after.as_bytes()[..7].iter().all(|b| is_word_byte(*b))
        {
            let tail = &after[7..];
            if let Some(&prefix) = prefixes.iter().find(|p| {
                tail.strip_prefix(**p)
                    .is_some_and(|r| r.starts_with(tail_end))
            }) {
                return Some((&after[..7], prefix));
            }
        }
        rest = &rest[pos + 1..];
    }
    None
}

fn is_not_a_lane(line: &str) -> bool {
    let Some((idx, _)) = line.char_indices().nth(17) else {
        return false;
    };
    let tail = &line[idx..];
    tail.starts_with("watchdog: ")
        || tail.starts_with("groom: ")
        || tail.starts_with("docs sweep: ")
}

fn matches_watchdog_stuck(s: &str, name: &str) -> bool {
    let prefix = format!("watchdog: {name} ");
    let mut rest = s;
    while let Some(pos) = rest.find(&prefix) {
        let after = &rest[pos + prefix.len()..];
        if let Some((word, tail)) = after.split_once(' ') {
            if !word.is_empty()
                && word.bytes().all(is_word_byte)
                && (tail.starts_with("stuck") || tail.starts_with("unstuck"))
            {
                return true;
            }
        }
        rest = &rest[pos + 1..];
    }
    false
}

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
        .filter(|l| !is_not_a_lane(l))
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
        Prices::round(ShipTimes::median(&xs[xs.len().saturating_sub(10)..]), 1)
    }
}

fn session_minutes(lines: &[String], label: &str, none: f64) -> f64 {
    let prefix = format!("  {label} session: ");
    let took: Vec<f64> = lines
        .iter()
        .filter_map(|l| {
            let (_, rest) = l.split_once(&prefix)?;
            let began = rest.rmatch_indices(" since ").find_map(|(i, _)| {
                let after = &rest[i + 7..];
                let token = after
                    .split(|c: char| !c.is_ascii_digit() && !matches!(c, '-' | 'T' | ':' | 'Z'))
                    .next()?;
                token
                    .ends_with('Z')
                    .then(|| token.parse::<Timestamp>().ok())
                    .flatten()
            })?;
            Some(seconds(began, stamp_at(l)?).max(0.0) / 60.0)
        })
        .collect();
    middle(&took, none)
}

fn sha_minutes(lines: &[String], none: f64, event: impl Fn(&str) -> Option<(&str, bool)>) -> f64 {
    let mut began: Vec<(String, Timestamp)> = vec![];
    let mut took = vec![];
    for l in lines {
        let (Some(at), Some((sha, started))) = (stamp_at(l), event(l)) else {
            continue;
        };
        if started {
            began.push((sha.to_string(), at));
        } else if let Some((_, was)) = began.iter().rev().find(|(prev, _)| *prev == sha) {
            took.push(seconds(*was, at) / 60.0);
        }
    }
    middle(&took, none)
}

fn check_minutes(lines: &[String]) -> f64 {
    sha_minutes(lines, 1.0, |l| {
        sha7_after(l, "build session: READY ")
            .map(|sha| (sha, true))
            .or_else(|| {
                sha7_before(l, &[" parses", " does not parse"], "").map(|(sha, _)| (sha, false))
            })
    })
}

fn cargo_minutes(lines: &[String]) -> f64 {
    sha_minutes(lines, 25.0, |l| {
        sha7_before(l, &[" runs", " passes", " fails"], " cargo")
            .map(|(sha, verb)| (sha, verb == " runs"))
    })
}

fn tests_minutes(lines: &[String]) -> f64 {
    sha_minutes(lines, 5.0, |l| {
        sha7_before(
            l,
            &[" runs", " passes", " fails"],
            " its changed files' tests",
        )
        .map(|(sha, verb)| (sha, verb == " runs"))
    })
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

#[derive(PartialEq, Eq)]
pub(crate) struct LogEnd {
    lines: usize,
    last: Option<String>,
    all: usize,
    all_last: Option<String>,
}

impl LogEnd {
    fn of(lines: &[String], all: &[String]) -> Self {
        Self {
            lines: lines.len(),
            last: lines.last().cloned(),
            all: all.len(),
            all_last: all.last().cloned(),
        }
    }
}

pub fn kept_usuals(kept: &mut Kept, lane: &str, lines: &[String], all: &[String]) -> Usual {
    let end = LogEnd::of(lines, all);
    if let Some((was, usual)) = kept.usuals.get(lane) {
        if *was == end {
            return *usual;
        }
    }
    kept.scanned += 1;
    let usual = usuals(lines, all);
    kept.usuals.insert(lane.to_string(), (end, usual));
    usual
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

pub fn gave_up(log: &[String], name: &str) -> bool {
    log.iter()
        .rev()
        .find(|l| matches_watchdog_stuck(text(l), name) || matches_watchdog_stuck(l, name))
        .is_some_and(|l| l.contains("left for the maintainer"))
}

pub fn since(now: Timestamp, secs: u64) -> Timestamp {
    now - SignedDuration::from_secs(i64::try_from(secs).unwrap_or(0))
}
