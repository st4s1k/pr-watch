use super::doctors::{LANES, RUNNERS};
use super::gateheld::GatePause;
use super::jobs::{walk, Walked};
use super::Kept;
use crate::control::worker::{LaneWorker, BUILD_LANES};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

const BUGS: &str = "[bugs] ";
const TOOLS: &str = "[tools] ";
const TESTFIX: &str = "[testfix] ";
const REFACTOR: &str = "[refactor] ";
const HAND: &str = "[hand] ";
const ERRORS: &str = "errors: ";

static STOP: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"stopping|left for the maintainer|stopped \(STOP|the queue is empty|no progress on|the lane's workers went down to"
    )
});
static STOP_WORDS: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r" stopping|no progress on|the queue is empty|stopped \(STOP|the lane's workers went down to"
    )
});
static NO_RESULT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"session: no result line \(see (\S+)\)"));
static NOT_A_LANE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^.{17}(watchdog|groom|docs sweep|health): "));
static WAITS: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^ {2}waits for (.+?), then (.+)$"));
static RELEASE_SUITE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^ {2}release suite (?:again )?on \w{7}: "));

pub(crate) fn stamped(line: &str) -> bool {
    let b = line.as_bytes();
    b.len() >= 16
        && b[..16].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 => *c == b':',
            _ => c.is_ascii_digit(),
        })
}

pub(crate) fn text(line: &str) -> &str {
    line.get(17..).unwrap_or("")
}

pub fn stamp_at(line: &str) -> Option<Timestamp> {
    let head = line.get(..16).filter(|_| stamped(line))?.replace(' ', "T");
    let at: jiff::civil::DateTime = head.parse().ok()?;
    Some(at.to_zoned(TimeZone::system()).ok()?.timestamp())
}

pub fn is_start(line: &str) -> bool {
    if !stamped(line) {
        return false;
    }
    let words = text(line);
    let words = match words.strip_prefix('[').and_then(|r| r.split_once("] ")) {
        Some((tag, rest)) if !tag.contains(']') => rest,
        _ => words,
    };
    words.starts_with("start: ")
}

pub fn since_resume(lines: &[String], lane_is_queue: bool, log: &[String]) -> Option<Timestamp> {
    let at = lines.iter().rposition(|l| is_start(l))?;
    let began = stamp_at(&lines[at])?;
    let top = log.iter().filter(|l| {
        let t = text(l);
        !lane_is_queue
            && stamped(l)
            && (t.starts_with("paused") || t.starts_with("resumed"))
            && t.contains("every runner")
    });
    let mut moves: Vec<&String> = lines[at..].iter().chain(top).collect();
    moves.sort_by_key(|l| l.get(..16).unwrap_or(""));
    let mut since = began;
    let mut paused = false;
    for l in moves {
        let (t, Some(when)) = (text(l), stamp_at(l)) else {
            continue;
        };
        if when < began {
            continue;
        }
        if t.starts_with("paused") && !t.starts_with("paused by the usage gate") {
            paused = true;
        } else if t.starts_with("resumed") && paused {
            paused = false;
            since = when;
        }
    }
    Some(since)
}

pub fn start_item(line: &str) -> String {
    let item = line.split_once("start: ").map_or("", |(_, rest)| rest);
    let item = item.split(" (while").next().unwrap_or("");
    item.split(" (from its parked build ")
        .next()
        .unwrap_or("")
        .to_string()
}

fn numbered(words: &str) -> bool {
    let Some(tag) = words
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
        .map(|(tag, _)| tag)
    else {
        return false;
    };
    tag.split_once(' ').is_some_and(|(lane, n)| {
        !lane.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
    })
}

pub fn split(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    split_walked(log, &walk(log))
}

pub(crate) fn split_walked(log: &[String], walked: &Walked) -> Vec<(&'static str, Vec<String>)> {
    let (mut items, mut bugs) = (vec![], vec![]);
    for (i, l) in log.iter().enumerate() {
        let words = text(l);
        if walked.job_lines.contains(&i)
            || NOT_A_LANE.is_match(l)
            || numbered(words)
            || [ERRORS, TOOLS, TESTFIX, REFACTOR, HAND]
                .iter()
                .any(|tag| words.starts_with(tag))
        {
            continue;
        }
        if words.starts_with(BUGS) && stamped(l) {
            bugs.push(format!("{}{}", &l[..17], &words[BUGS.len()..]));
        } else {
            items.push(l.clone());
        }
    }
    let mut all = vec![
        ("queue", items),
        ("bugs", bugs),
        ("testfix", tagged(log, TESTFIX)),
        ("tools", tagged(log, TOOLS)),
        ("refactor", tagged(log, REFACTOR)),
    ];
    all.extend(workers_lines(log));
    all
}

pub fn watched(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let walked = walk(log);
    let mut all = split_walked(log, &walked);
    all.push((
        "tests",
        log.iter()
            .enumerate()
            .filter(|(i, _)| walked.job_lines.contains(i))
            .map(|(_, l)| l.clone())
            .collect(),
    ));
    all.push(("errors", tagged(log, ERRORS)));
    all
}

fn workers_lines(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let mut seen: Vec<(String, u32)> = vec![];
    for l in log {
        let Some(tag) = text(l)
            .strip_prefix('[')
            .and_then(|rest| rest.split_once("] "))
            .map(|(tag, _)| tag)
        else {
            continue;
        };
        let Some((state, n)) = tag.split_once(' ').filter(|_| numbered(text(l))) else {
            continue;
        };
        let Ok(n) = n.parse::<u32>() else { continue };
        let build = LANES
            .iter()
            .take(RUNNERS)
            .any(|row| row.1 == state && BUILD_LANES.contains(&row.0));
        if n >= 2 && build && !seen.iter().any(|(s, m)| s == state && *m == n) {
            seen.push((state.to_string(), n));
        }
    }
    seen.into_iter()
        .map(|(state, n)| {
            (
                LaneWorker::kept(LaneWorker::marks("", &state, n)),
                tagged(log, &LaneWorker::tag(&state, n)),
            )
        })
        .collect()
}

pub(crate) fn tagged(log: &[String], tag: &str) -> Vec<String> {
    let mine = |l: &String| {
        (text(l).starts_with(tag) && stamped(l))
            .then(|| format!("{}{}", &l[..17], &text(l)[tag.len()..]))
    };
    log.iter().filter_map(mine).collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Stopped {
    pub item: String,
    pub why: String,
    pub said: String,
    pub time: String,
}

const RESTART_GRACE_SECS: i64 = 180;

pub fn restarting(lines: &[String], now: Timestamp) -> bool {
    let Some(last) = lines.last() else {
        return false;
    };
    if !text(last).starts_with("its code changed") {
        return false;
    }
    let Some(at) = stamp_at(last) else {
        return false;
    };
    (0..=RESTART_GRACE_SECS).contains(&(now.as_second() - at.as_second()))
}

pub fn calm_why(why: &str) -> bool {
    why.contains("the queue is empty")
        || why.starts_with("stopped (STOP")
        || why.contains("the lane's workers went down to")
}

pub fn calm(s: &Stopped) -> bool {
    calm_why(&s.why)
}

fn said(kept: &mut Kept, path: &str) -> String {
    for name in [path.to_string(), format!("{path}.err")] {
        let text = kept.read(Path::new(&name)).unwrap_or_default();
        if let Some(last) = text.lines().map(str::trim).rfind(|l| !l.is_empty()) {
            return last.chars().take(200).collect();
        }
    }
    String::new()
}

pub fn stopped(kept: &mut Kept, lines: &[String]) -> Option<Stopped> {
    let last = lines.last()?;
    let began = lines
        .iter()
        .rposition(|l| {
            let t = text(l);
            t.starts_with("started:") || t.contains("its code changed")
        })
        .map_or(0, |i| i + 1);
    let lines = &lines[began..];
    let after16 = |l: &str| l.get(16..).unwrap_or("").to_string();
    let Some(at) = lines
        .iter()
        .rposition(|l| stamped(l) && STOP.is_match(&after16(l)))
    else {
        return Some(Stopped {
            item: String::new(),
            why: format!("it ended with no word of its own (last: {})", text(last)),
            said: String::new(),
            time: last.get(11..16).unwrap_or("").to_string(),
        });
    };
    let start = lines[..at].iter().rposition(|l| is_start(l));
    let item = start.map_or(String::new(), |i| start_item(&lines[i]));
    let from = start.map_or(0, |i| i + 1);
    let stop = lines[from..=at]
        .iter()
        .rev()
        .find(|l| STOP_WORDS.is_match(&after16(l)));
    let words = stop.map(|l| after16(l).trim().to_string());
    let why = match &words {
        None => after16(&lines[at]).trim().to_string(),
        Some(w) => w
            .split_once("stopping: ")
            .map_or(w.clone(), |(_, rest)| rest.to_string()),
    };
    let last = lines[from..]
        .iter()
        .rev()
        .find_map(|l| NO_RESULT.captures(l).map(|c| c[1].to_string()));
    let said = last.map_or(String::new(), |path| said(kept, &path));
    Some(Stopped {
        item,
        why,
        said,
        time: lines[at].get(11..16).unwrap_or("").to_string(),
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NotApplied {
    pub time: String,
    pub lane: String,
    pub text: String,
}

static NOT_APPLIED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(\[[a-z]+(?: \d+)?\] )?  (not queued: .+)$"));

static CLOUD_BLOCKED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(\[[a-z]+(?: \d+)?\] )?  cloud blocked: (.+)$"));

pub fn not_applied(log: &[String], now: Timestamp) -> Vec<NotApplied> {
    matching(log, now, *NOT_APPLIED)
}

pub fn cloud_blocked(log: &[String], now: Timestamp) -> Vec<NotApplied> {
    matching(log, now, *CLOUD_BLOCKED)
}

fn matching(log: &[String], now: Timestamp, pattern: &Regex) -> Vec<NotApplied> {
    let since = now.as_second() - 24 * 3600;
    let mut out: Vec<NotApplied> = vec![];
    for l in log {
        if stamp_at(l).is_none_or(|at| at.as_second() <= since) {
            continue;
        }
        let Some(c) = pattern.captures(text(l)) else {
            continue;
        };
        let lane = c.get(1).map_or("", |m| {
            m.as_str().trim().trim_matches(|ch| ch == '[' || ch == ']')
        });
        let n = NotApplied {
            time: l.get(..16).unwrap_or("").to_string(),
            lane: lane.to_string(),
            text: c[2].to_string(),
        };
        out.push(n);
    }
    out
}

pub fn lock_wait_for(lines: &[String]) -> Option<String> {
    let last = lines.iter().rev().find(|l| !NOT_A_LANE.is_match(l))?;
    WAITS.captures(text(last)).map(|c| c[1].to_string())
}

pub fn in_release_suite(lines: &[String]) -> bool {
    lines
        .iter()
        .rev()
        .find(|l| !NOT_A_LANE.is_match(l))
        .is_some_and(|l| RELEASE_SUITE.is_match(text(l)))
}

pub fn room_note(lines: &[String]) -> Option<GatePause> {
    static ROOM: LazyLock<&'static Regex> =
        LazyLock::new(|| lazy_regex::regex!(r"Room about ((?:\w+ )?\d\d:\d\d)"));
    let last = lines.iter().rev().find(|l| !l.trim().is_empty())?;
    let note = last.split_once(crate::cmds::usage::gate::WAITS)?.1;
    let until = ROOM
        .captures(note)
        .map_or(String::new(), |c| c[1].to_string());
    Some(GatePause {
        until,
        next_look: String::new(),
    })
}
