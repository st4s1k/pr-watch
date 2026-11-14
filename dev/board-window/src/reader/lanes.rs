// The runners' own lines in queue.log (the read in Rust, part 5): whose each line is, the usage gate's pause, why a runner
// stopped, and what it waits for at the ship lock. It was devboard/hooks/reader/lanes.ts, lockwait.ts and finished.ts.
// The tests job's own lines are found in jobs.rs.
use super::doctors::{LANES, RUNNERS};
use super::jobs::job_lines;
use crate::control::builder::{self, kept, BUILD_LANES};
use super::Kept;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

const BUGS: &str = "[bugs] ";
const TOOLS: &str = "[tools] ";
const TESTFIX: &str = "[testfix] ";
const REFACTOR: &str = "[refactor] ";
pub(crate) const REFACTOR2: &str = "[refactor 2] ";
const ERRORS: &str = "errors: ";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

pub(crate) static GATE_NOTE: LazyLock<Regex> = LazyLock::new(|| re(r"^Build (paused|waits for room):"));
static STOP: LazyLock<Regex> = LazyLock::new(|| re(r"stopping|left for the maintainer|stopped \(STOP|the queue is empty|no progress on"));
static STOP_WORDS: LazyLock<Regex> = LazyLock::new(|| re(r" stopping|no progress on|the queue is empty|stopped \(STOP"));
static NO_RESULT: LazyLock<Regex> = LazyLock::new(|| re(r"session: no result line \(see (\S+)\)"));
static PAUSE_EDGE: LazyLock<Regex> = LazyLock::new(|| re(r"^.{17} *(started|resume pressed|goes on|gate open|gate changed|waits: \d+ bugs)"));
static ROOM: LazyLock<Regex> = LazyLock::new(|| re(r"(?:Room about|On pace again about|No pause from) ((?:\w+ )?\d\d:\d\d)"));
static LOOK: LazyLock<Regex> = LazyLock::new(|| re(r"looking again about (\d\d:\d\d)"));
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

/// The usage gate's note before a runner's pause line has no stamp: it belongs to the lane of the line after it, which
/// this gives (none for any other line). Each runner writes its own at each look, one after the other
fn note_of(log: &[String], i: usize) -> Option<&String> {
    if !GATE_NOTE.is_match(&log[i]) {
        return None;
    }
    log.get(i + 1).filter(|next| stamped(next))
}

/// What a "start: " line builds
pub fn start_item(line: &str) -> String {
    let item = line.split_once("start: ").map_or("", |(_, rest)| rest);
    item.split(" (while").next().unwrap_or("").to_string()
}

/// A line of a lane's builder 2 or more: "[bugs 2] ", "[queue 3] " (builder 1 keeps the lane's own tag)
fn numbered(words: &str) -> bool {
    let Some(tag) = words.strip_prefix('[').and_then(|rest| rest.split_once("] ")).map(|(tag, _)| tag) else { return false };
    tag.split_once(' ').is_some_and(|(lane, n)| !lane.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The lines of each runner, keyed as the read keys its lanes (queue, bugs, testfix, tools, refactor): the feature runner's
/// (the tests job's, the errors loop's and the other runners' left out), the bug runner's with its "[bugs] " off, and the
/// others' with their tag off; each gate note with its runner's lines
pub fn split(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let job = job_lines(log);
    let (mut items, mut bugs) = (vec![], vec![]);
    for (i, l) in log.iter().enumerate() {
        let note = note_of(log, i);
        let line = note.unwrap_or(l);
        let words = text(line);
        if job.contains(&i) || numbered(words) || [ERRORS, TOOLS, TESTFIX, REFACTOR, REFACTOR2].iter().any(|tag| words.starts_with(tag)) {
            continue;
        }
        if words.starts_with(BUGS) && stamped(line) {
            bugs.push(if note.is_some() { l.clone() } else { format!("{}{}", &line[..17], &words[BUGS.len()..]) });
        } else {
            items.push(l.clone());
        }
    }
    vec![("queue", items), ("bugs", bugs), ("testfix", tagged(log, TESTFIX)), ("tools", tagged(log, TOOLS)), ("refactor", tagged(log, REFACTOR)), ("refactor2", tagged(log, REFACTOR2))]
}

/// The lines each lane the watchdog watches has, keyed as `split` keys them, then the tests job's (tests) and the errors loop's
/// (errors): it was laneLines in devboard/hooks/reader/watchlanes.ts. The feature runner's are not the watchdog's, the
/// groom's or the sweep's. The health loop writes none
pub fn watched(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let mut all = split(log);
    all.retain(|(key, _)| *key != "refactor2"); // part 3 takes it out of split
    if let Some((_, items)) = all.iter_mut().find(|(key, _)| *key == "queue") {
        items.retain(|l| !NOT_A_LANE.is_match(l));
    }
    let job = job_lines(log);
    all.push(("tests", log.iter().enumerate().filter(|(i, _)| job.contains(i)).map(|(_, l)| l.clone()).collect()));
    all.push(("errors", tagged(log, ERRORS)));
    all.extend(builders_lines(log));
    all
}

/// The lines of each builder 2 or more of a build lane, keyed by its mark ("bugs2", "queue3", "refactor2"), in the order first seen
fn builders_lines(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let mut seen: Vec<(String, u32)> = vec![];
    for l in log {
        let Some(tag) = text(l).strip_prefix('[').and_then(|rest| rest.split_once("] ")).map(|(tag, _)| tag) else { continue };
        let Some((state, n)) = tag.split_once(' ').filter(|_| numbered(text(l))) else { continue };
        let Ok(n) = n.parse::<u32>() else { continue };
        let build = LANES.iter().take(RUNNERS).any(|row| row.1 == state && BUILD_LANES.contains(&row.0));
        if n >= 2 && build && !seen.iter().any(|(s, m)| s == state && *m == n) {
            seen.push((state.to_string(), n));
        }
    }
    seen.into_iter().map(|(state, n)| (kept(builder::marks("", &state, n)), tagged(log, &builder::tag(&state, n)))).collect()
}

/// The lines of the runner whose queue.log lines start `tag`, the tag taken off; its gate notes kept as they are
pub(crate) fn tagged(log: &[String], tag: &str) -> Vec<String> {
    let mine = |(i, l): (usize, &String)| {
        if let Some(note) = note_of(log, i) {
            return text(note).starts_with(tag).then(|| l.clone());
        }
        (text(l).starts_with(tag) && stamped(l)).then(|| format!("{}{}", &l[..17], &text(l)[tag.len()..]))
    };
    log.iter().enumerate().filter_map(mine).collect()
}

/// The usage gate's pause: when the room comes ("" when its note names no time) and when the runner looks next
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct GatePause {
    pub until: String,
    pub next_look: String,
}

/// The time a gate note names ("11:31", "Thu 14:20"), "" when it names none
pub(crate) fn room_at(note: &str) -> String {
    ROOM.captures(note).map_or(String::new(), |c| c[1].to_string())
}

/// When the runner looks next: its own "looking again about 11:32", else its stamp and 30 min
fn look_at(line: &str) -> String {
    if let Some(c) = LOOK.captures(line) {
        return c[1].to_string();
    }
    let Some(at) = stamp_at(line) else { return String::new() };
    (at + SignedDuration::from_mins(30)).to_zoned(TimeZone::system()).strftime("%H:%M").to_string()
}

/// The usage gate's pause, from a runner's own lines: its newest gate line says "paused by the usage gate", or that a VIP
/// builds "past the shut usage gate" (said after the wait ended on "gate changed: going on", which says nothing of the gate),
/// and no "started:", resume, "goes on", "gate open" or Bugs wait came after it (other lines may: a release, a groom). A
/// "start: " does not end it: only a VIP item builds past the shut gate, so the gate is shut until one of those lines says
/// it is not
pub fn paused(lines: &[String]) -> Option<GatePause> {
    let shut_line = |l: &String| l.contains("paused by the usage gate") || l.contains("past the shut usage gate");
    let edge = lines.iter().rposition(|l| shut_line(l) || PAUSE_EDGE.is_match(l))?;
    let last = &lines[edge];
    if !shut_line(last) {
        return None;
    }
    // The pause is the one its own line began ("paused by the usage gate"; a VIP line, said after "gate changed", goes on with it)
    let own = lines[..=edge].iter().rposition(|l| l.contains("paused by the usage gate")).unwrap_or(edge);
    let began = lines[..own].iter().rposition(|l| PAUSE_EDGE.is_match(l)).map_or(0, |i| i + 1); // a note before it belongs to an earlier pause
    let note = lines[began..own].iter().rev().find(|l| GATE_NOTE.is_match(l));
    Some(GatePause { until: room_at(note.map_or("", String::as_str)), next_look: look_at(&lines[own]) }) // its own look time, else a VIP line's stamp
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
    let at = lines.iter().rposition(|l| stamped(l) && STOP.is_match(&after16(l)))?;
    let start = lines[..at].iter().rposition(|l| l.contains(" start: "));
    let item = start.map_or(String::new(), |i| start_item(&lines[i]));
    let from = start.map_or(0, |i| i + 1);
    let stop = lines[from..=at].iter().rev().find(|l| STOP_WORDS.is_match(&after16(l)));
    let words = stop.map(|l| after16(l).trim().to_string());
    let why = match &words {
        None => after16(&lines[at]).trim().to_string(),
        Some(w) => w.split_once("stopping: ").map_or(w.clone(), |(_, rest)| rest.to_string()),
    };
    let last = lines[from..].iter().rev().find_map(|l| NO_RESULT.captures(l).map(|c| c[1].to_string()));
    let said = last.map_or(String::new(), |path| said(kept, &path));
    Some(Stopped { item, why, said, time: lines[at].get(11..16).unwrap_or("").to_string() })
}

/// A line queue-add or a queue move could not queue: the log line's time ("2026-10-31 09:15"), the runner ("" the feature
/// runner, bugs, testfix or refactor) and what it said
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NotApplied {
    pub time: String,
    pub lane: String,
    pub text: String,
}

static NOT_APPLIED: LazyLock<Regex> = LazyLock::new(|| re(r"^(\[bugs\] |\[testfix\] |\[rust\] )?  (not queued: .+)$"));

/// What a runner could not queue in the last day, oldest first
pub fn not_applied(log: &[String], now: Timestamp) -> Vec<NotApplied> {
    let since = now.as_second() - 24 * 3600;
    let mut out: Vec<NotApplied> = vec![];
    for l in log {
        if !stamp_at(l).is_some_and(|at| at.as_second() > since) {
            continue;
        }
        let Some(c) = NOT_APPLIED.captures(text(l)) else { continue };
        let lane = c.get(1).map_or("", |m| m.as_str().trim().trim_matches(|ch| ch == '[' || ch == ']'));
        let n = NotApplied { time: l.get(..16).unwrap_or("").to_string(), lane: lane.to_string(), text: c[2].to_string() };
        out.push(n);
    }
    out
}

/// Whether a runner waits at the ship lock: its last line of its own says "waits for <whose step>, then <what it does>"
/// (hold.ts says it once and nothing more until it has the lock). The watchdog's, the groom's and the sweep's lines are no
/// runner's
pub fn lock_wait(lines: &[String]) -> bool {
    lines.iter().rev().find(|l| !NOT_A_LANE.is_match(l)).is_some_and(|l| WAITS.is_match(text(l)))
}

#[cfg(test)]
mod tests {
    use super::{split, watched};

    #[test]
    fn watched_keys_every_builder_by_its_mark() {
        let log = ["2026-11-04 10:00 [bugs 2] start: X.", "2026-11-04 10:01 [queue 3] start: Y.", "2026-11-04 10:02 [refactor 2] start: Z."].map(String::from);
        let all = watched(&log);
        let of = |key: &str| all.iter().filter(|(k, _)| *k == key).map(|(_, l)| l.clone()).collect::<Vec<_>>();
        assert_eq!(of("bugs2"), [["2026-11-04 10:00 start: X."]]);
        assert_eq!(of("queue3"), [["2026-11-04 10:01 start: Y."]]);
        assert_eq!(of("refactor2"), [["2026-11-04 10:02 start: Z."]], "once, from the generic key");
        assert!(of("queue")[0].is_empty() && of("bugs")[0].is_empty());
    }

    #[test]
    fn split_leaves_the_second_refactor_builders_lines_out_of_every_lane() {
        let log = ["2026-11-04 10:00 [refactor 2] start: an item", "2026-11-04 10:01 [refactor] start: another"].map(String::from);
        let lanes = split(&log);
        let of = |key: &str| lanes.iter().find(|(k, _)| *k == key).unwrap().1.clone();
        assert!(of("queue").is_empty(), "not in the feature runner's lines");
        assert_eq!(of("refactor"), ["2026-11-04 10:01 start: another"], "nor in the Refactor runner's");
        assert_eq!(of("refactor2"), ["2026-11-04 10:00 start: an item"], "its own lines are its lane's");
    }

    #[test]
    fn watched_gives_each_lane_its_lines_the_feature_runner_without_the_watchdogs_and_the_jobs_and_errors_too() {
        let log = [
            "2026-11-04 10:00 start: a feature",
            "2026-11-04 10:01 watchdog: looked",
            "2026-11-04 10:02 groom: swept",
            "2026-11-04 10:03 docs sweep: done",
            "2026-11-04 10:04 [tools] start: a tool",
            "2026-11-04 10:05 errors: triaged 2",
        ]
        .map(String::from);
        let lanes = watched(&log);
        let of = |key: &str| lanes.iter().find(|(k, _)| *k == key).unwrap().1.clone();
        assert_eq!(of("queue"), ["2026-11-04 10:00 start: a feature"], "no watchdog, groom or sweep line");
        assert_eq!(of("tools"), ["2026-11-04 10:04 start: a tool"]);
        assert_eq!(of("errors"), ["2026-11-04 10:05 triaged 2"]);
        assert!(of("tests").is_empty() && of("bugs").is_empty());
    }
}
