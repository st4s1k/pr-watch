// The runners' own lines in queue.log (the read in Rust, part 5): whose each line is, the usage gate's pause, why a runner
// stopped, and what it waits for at the ship lock. It was devboard/hooks/reader/lanes.ts, lockwait.ts and finished.ts.
// The tests job's own lines are found in jobs.rs.
use super::doctors::{LANES, RUNNERS};
use super::jobs::job_lines;
use super::Kept;
use crate::control::builder::{LaneBuilder, BUILD_LANES};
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
const ERRORS: &str = "errors: ";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static STOP: LazyLock<Regex> = LazyLock::new(|| {
    re(r"stopping|left for the maintainer|stopped \(STOP|the queue is empty|no progress on")
});
static STOP_WORDS: LazyLock<Regex> =
    LazyLock::new(|| re(r" stopping|no progress on|the queue is empty|stopped \(STOP"));
static NO_RESULT: LazyLock<Regex> = LazyLock::new(|| re(r"session: no result line \(see (\S+)\)"));
static NOT_A_LANE: LazyLock<Regex> = LazyLock::new(|| re(r"^.{17}(watchdog|groom|docs sweep): "));
static WAITS: LazyLock<Regex> = LazyLock::new(|| re(r"^ {2}waits for (.+?), then (.+)$"));

/// Whether the line begins with a stamp ("2026-10-07 14:41")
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

/// A line's words after its stamp and the space: JavaScript's slice(17), "" for a shorter line
pub(crate) fn text(line: &str) -> &str {
    line.get(17..).unwrap_or("")
}

/// A line's time, in this Mac's zone; none for a line without a stamp
pub(crate) fn stamp_at(line: &str) -> Option<Timestamp> {
    let head = line.get(..16).filter(|_| stamped(line))?.replace(' ', "T");
    let at: jiff::civil::DateTime = head.parse().ok()?;
    Some(at.to_zoned(TimeZone::system()).ok()?.timestamp())
}

/// What a "start: " line builds
pub fn start_item(line: &str) -> String {
    let item = line.split_once("start: ").map_or("", |(_, rest)| rest);
    item.split(" (while").next().unwrap_or("").to_string()
}

/// A line of a lane's builder 2 or more: "[bugs 2] ", "[queue 3] " (builder 1 keeps the lane's own tag)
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

/// The lines of each runner, keyed as the read keys its lanes (queue, bugs, testfix, tools, refactor): the feature runner's
/// (the tests job's, the errors loop's and the other runners' left out), the bug runner's with its "[bugs] " off, and the
/// others' with their tag off; each gate note with its runner's lines
pub fn split(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let job = job_lines(log);
    let (mut items, mut bugs) = (vec![], vec![]);
    for (i, l) in log.iter().enumerate() {
        let words = text(l);
        if job.contains(&i)
            || numbered(words)
            || [ERRORS, TOOLS, TESTFIX, REFACTOR]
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
    all.extend(builders_lines(log));
    all
}

/// The lines each lane the watchdog watches has, keyed as `split` keys them, then the tests job's (tests) and the errors loop's
/// (errors): it was laneLines in devboard/hooks/reader/watchlanes.ts. The feature runner's are not the watchdog's, the
/// groom's or the sweep's. The health loop writes none
pub fn watched(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let mut all = split(log);
    if let Some((_, items)) = all.iter_mut().find(|(key, _)| *key == "queue") {
        items.retain(|l| !NOT_A_LANE.is_match(l));
    }
    let job = job_lines(log);
    all.push((
        "tests",
        log.iter()
            .enumerate()
            .filter(|(i, _)| job.contains(i))
            .map(|(_, l)| l.clone())
            .collect(),
    ));
    all.push(("errors", tagged(log, ERRORS)));
    all
}

/// The lines of each builder 2 or more of a build lane, keyed by its mark ("bugs2", "queue3", "refactor2"), in the order first seen
fn builders_lines(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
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
                LaneBuilder::kept(LaneBuilder::marks("", &state, n)),
                tagged(log, &LaneBuilder::tag(&state, n)),
            )
        })
        .collect()
}

/// The lines of the runner whose queue.log lines start `tag`, the tag taken off
pub(crate) fn tagged(log: &[String], tag: &str) -> Vec<String> {
    let mine = |l: &String| {
        (text(l).starts_with(tag) && stamped(l))
            .then(|| format!("{}{}", &l[..17], &text(l)[tag.len()..]))
    };
    log.iter().filter_map(mine).collect()
}

/// Why a runner stopped, the item it was on, what its last session said and when
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Stopped {
    pub item: String,
    pub why: String,
    pub said: String,
    pub time: String,
}

/// No fault in a stop: its queue ran out, or you stopped it
pub fn calm(s: &Stopped) -> bool {
    s.why.contains("the queue is empty") || s.why.starts_with("stopped (STOP")
}

/// The last words of a session that ended with no result line: its answer file's, else its errors'
fn said(kept: &mut Kept, path: &str) -> String {
    for name in [path.to_string(), format!("{path}.err")] {
        let text = kept.read(Path::new(&name)).unwrap_or_default();
        if let Some(last) = text.lines().map(str::trim).rfind(|l| !l.is_empty()) {
            return last.chars().take(200).collect();
        }
    }
    String::new()
}

/// What the runner stopped on, why, and what its last session said; none when its lines do not say it stopped
pub fn stopped(kept: &mut Kept, lines: &[String]) -> Option<Stopped> {
    let after16 = |l: &str| l.get(16..).unwrap_or("").to_string();
    let at = lines
        .iter()
        .rposition(|l| stamped(l) && STOP.is_match(&after16(l)))?;
    let start = lines[..at].iter().rposition(|l| l.contains(" start: "));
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

/// A line queue-add or a queue move could not queue: the log line's time ("2026-10-31 09:15"), the runner ("" the feature
/// runner, bugs, testfix or refactor) and what it said
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NotApplied {
    pub time: String,
    pub lane: String,
    pub text: String,
}

static NOT_APPLIED: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(\[bugs\] |\[testfix\] |\[rust\] )?  (not queued: .+)$"));

/// What a runner could not queue in the last day, oldest first
pub fn not_applied(log: &[String], now: Timestamp) -> Vec<NotApplied> {
    let since = now.as_second() - 24 * 3600;
    let mut out: Vec<NotApplied> = vec![];
    for l in log {
        if !stamp_at(l).is_some_and(|at| at.as_second() > since) {
            continue;
        }
        let Some(c) = NOT_APPLIED.captures(text(l)) else {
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

/// Whether a runner waits at the ship lock: its last line of its own says "waits for <whose step>, then <what it does>"
/// (hold.ts says it once and nothing more until it has the lock). The watchdog's, the groom's and the sweep's lines are no
/// runner's
pub fn lock_wait(lines: &[String]) -> bool {
    lines
        .iter()
        .rev()
        .find(|l| !NOT_A_LANE.is_match(l))
        .is_some_and(|l| WAITS.is_match(text(l)))
}

#[cfg(test)]
#[path = "tests/lanes.rs"]
mod tests;
