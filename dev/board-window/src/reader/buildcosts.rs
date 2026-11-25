// What each build that finished cost on its own and how long it took, with its item's size and kind, and from them what a
// queued item is expected to cost and take (the read in Rust, part 6). It was devboard/hooks/reader/buildcosts.ts and
// expected.ts. The builds are the answers in
// sessions/ named <time>-build.txt: one is read once, when its result says READY (its log and its agents', its plan and failed
// sessions' too), and kept in state/.board-build-costs.json with the newest 60; a few new ones are read in a pass. A file
// of its own.
use super::building::Building;
use super::items::{self, same_title, Kind, Size};
use super::queue::QueueRow;
use super::sessions::Cost;
use super::ship::ShipTimes;
use super::transcripts::{logs_of, read_on, Place};
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The newest builds kept
const KEPT: usize = 60;
/// Builds read for the first time in one pass
const NEW: usize = 2;
/// No result 12 h on: a session cut short or gone
const ENDED: i64 = 12 * 3600;
/// The builds that count for an estimate
const LAST: usize = 10;

static STAMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)?-[^/]*$").expect("a fixed pattern")
});

/// One build that finished: what it cost on its own (M units), its item's size and kind ("" when its file is gone), and how
/// long it took, minutes (none: its answer is gone); the lane that built it (its .how's second line) and its result after
/// "READY " (the commit and the title), for the In flight card to find its own build by
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Built {
    pub units: f64,
    pub size: String,
    pub kind: String,
    pub minutes: Option<f64>,
    pub lane: String,
    pub ready: String,
    /// The build session's id, whose transcript the In flight Build opens once the build is over
    pub sid: String,
}

/// A build as kept: units none for one with no cost to go by (parked, cut short, gone, or its logs not read whole)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
struct Entry {
    units: Option<f64>,
    #[serde(default)]
    size: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    minutes: Option<f64>,
    #[serde(default)]
    lane: String,
    #[serde(default)]
    ready: String,
    #[serde(default)]
    sid: String,
}

/// The last non-empty line of a text, trimmed
fn last_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

/// A number to `digits` places, a half to the even one as Python's round
pub(crate) fn round(x: f64, digits: i32) -> f64 {
    let p = 10f64.powi(digits);
    (x * p).round_ties_even() / p
}

/// What an expected cost is in % of the 5-hour window, to a tenth
pub(crate) fn window_pct(cost: f64, unit: f64) -> f64 {
    round(cost / unit, 1)
}

/// How long the build of `answer` (sessions/20261013-231107-build.txt) took, minutes to a tenth: from its name's time to the
/// answer's last write; none with its answer gone
fn took(answer: &Path) -> Option<f64> {
    let c = STAMP.captures(answer.file_name()?.to_str()?)?;
    let n = |i: usize| {
        c.get(i)
            .map_or(0, |m| m.as_str().parse::<i8>().unwrap_or(0))
    };
    let date = jiff::civil::Date::new(c[1].parse().ok()?, n(2), n(3)).ok()?;
    let began = date
        .to_datetime(jiff::civil::Time::new(n(4), n(5), n(6), 0).ok()?)
        .to_zoned(TimeZone::system())
        .ok()?;
    let written = Timestamp::try_from(fs::metadata(answer).ok()?.modified().ok()?).ok()?;
    Some(round(
        (written.as_millisecond() - began.timestamp().as_millisecond()) as f64 / 60000.0,
        1,
    ))
}

/// The logs of the session `sid` (its own and its agents'), none when it has no id or no log
fn logs(claude: &Path, sid: &str) -> Vec<PathBuf> {
    if sid.is_empty() {
        vec![]
    } else {
        logs_of(claude, sid, "")
    }
}

/// What these logs cost together, M units: each read from its start to its end; none when a read stopped short of the end
/// (a log that cannot be opened, or a last line not finished), so a low figure is never kept as the build's cost
fn units_of(logs: &[PathBuf]) -> Option<f64> {
    let mut raw = 0.0;
    for log in logs {
        let mut place = Place::default();
        read_on(log, &mut place);
        if place.at != fs::metadata(log).ok()?.len() {
            return None;
        }
        raw += place.units;
    }
    Some(raw / 1e6)
}

/// What the sessions named on the .how's 4th and 5th lines cost together (an item's plan sessions and failed builds), by
/// their answer files in the same folder; one with no session id or no log is nothing (a plan whose log is gone), one not
/// read whole is none
fn named_cost(kept: &mut Kept, answers: &Path, claude: &Path, how: &[&str]) -> Option<f64> {
    let names = [how.get(3), how.get(4)]
        .into_iter()
        .flatten()
        .flat_map(|l| l.split_whitespace());
    let ok = |n: &&str| {
        n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    let mut total = 0.0;
    for name in names.filter(ok) {
        let sid = last_line(
            &kept
                .read(&answers.join(format!("{name}.sid")))
                .unwrap_or_default(),
        );
        total += units_of(&logs(claude, &sid))?;
    }
    Some(total)
}

/// The item's size and kind, from its item file in its lane's queue folder (else its done folder): the .how's second line
/// names the lane
fn tagged(kept: &mut Kept, tools: &Path, lane: &str, item: &str) -> (String, String) {
    let folder = match lane {
        "bugs" => "bugs",
        "testfix" => "tests",
        "tools" => "tools",
        "refactor" => "refactor",
        _ => "app",
    };
    for sub in [folder.to_string(), format!("done/{folder}")] {
        let found = items::fields_in(kept, &DevHome::of(&tools).join("queue"), &sub);
        if let Some((i, _, _)) = found
            .rows
            .iter()
            .find(|(i, _, _)| same_title(&i.title, item))
        {
            return (i.size.word().to_string(), i.kind.word().to_string());
        }
    }
    (String::new(), String::new())
}

/// How old a file is, seconds; none when it is not there
fn age(path: &Path, now: Timestamp) -> Option<i64> {
    let written = Timestamp::try_from(fs::metadata(path).ok()?.modified().ok()?).ok()?;
    Some(now.as_second() - written.as_second())
}

/// One build session by its answer file: its cost, size, kind and time once it said READY; none while it runs
fn read_build(
    kept: &mut Kept,
    tools: &Path,
    claude: &Path,
    answer: &Path,
    now: Timestamp,
) -> Option<Entry> {
    let said = kept.read(answer).unwrap_or_default();
    let result = said
        .lines()
        .rfind(|l| {
            ["READY ", "WAITING ", "FAILED ", "PARKED "]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .unwrap_or("");
    let sid_file = PathBuf::from(format!("{}.sid", answer.display()));
    let Some(ready) = result.strip_prefix("READY ") else {
        let old = age(answer, now)
            .or_else(|| age(&sid_file, now))
            .is_none_or(|a| a > ENDED);
        return (!result.is_empty() || old).then(Entry::default);
    };
    let item = ready.split_once(' ').map_or("", |(_, rest)| rest);
    let sid = last_line(&kept.read(&sid_file).unwrap_or_default());
    let own = logs(claude, &sid);
    if own.is_empty() {
        return Some(Entry::default()); // no log to count: no build to go by
    }
    let how_text = kept
        .read(&PathBuf::from(format!("{}.how", answer.display())))
        .unwrap_or_default();
    let how: Vec<&str> = how_text.lines().collect();
    let named = named_cost(kept, &DevHome::of(&tools).join("sessions"), claude, &how);
    let Some(units) = units_of(&own).zip(named).map(|(own, named)| own + named) else {
        return Some(Entry::default()); // a log not read whole: no build to go by
    };
    let lane = lane_of(&how);
    let (size, kind) = tagged(kept, tools, lane, item);
    Some(Entry {
        units: Some(units),
        size,
        kind,
        minutes: took(answer),
        lane: lane.into(),
        ready: ready.into(),
        sid,
    })
}

/// The lane a build's .how names on its second line
fn lane_of<'a>(how: &[&'a str]) -> &'a str {
    how.get(1).map_or("", |l| l.trim())
}

/// A kept build's lane, result and session id, read once from its answer when they were not kept with it; whether it found them
/// (an answer that is gone leaves the build with no result, so no card finds it)
fn fill(kept: &mut Kept, answer: &Path, entry: &mut Entry) -> bool {
    let said = kept.read(answer).unwrap_or_default();
    let Some(ready) = said
        .lines()
        .rfind(|l| l.starts_with("READY "))
        .and_then(|l| l.strip_prefix("READY "))
    else {
        return false;
    };
    let how_text = kept
        .read(&PathBuf::from(format!("{}.how", answer.display())))
        .unwrap_or_default();
    entry.lane = lane_of(&how_text.lines().collect::<Vec<_>>()).to_string();
    entry.ready = ready.to_string();
    entry.sid = last_line(
        &kept
            .read(&PathBuf::from(format!("{}.sid", answer.display())))
            .unwrap_or_default(),
    );
    true
}

/// The kept builds, from our own file; none when it is not there
fn stored(kept: &mut Kept, state: &Path) -> BTreeMap<String, Entry> {
    kept.json(&state.join(".board-build-costs.json"))
        .and_then(|j| serde_json::from_value(j).ok())
        .unwrap_or_default()
}

/// The builds that finished, oldest first: each one's own cost in M units with its item's size and kind and how long it took
pub fn read(kept: &mut Kept, tools: &Path, claude: &Path) -> Vec<Built> {
    read_at(kept, tools, claude, Timestamp::now())
}

/// The same as of `now`
pub fn read_at(kept: &mut Kept, tools: &Path, claude: &Path, now: Timestamp) -> Vec<Built> {
    let (state, answers) = (
        DevHome::of(&tools).join("state"),
        DevHome::of(&tools).join("sessions"),
    );
    let mut store = stored(kept, &state);
    let mut names: Vec<String> = fs::read_dir(&answers)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.retain(|n| n.ends_with("-build.txt.sid") && !n.starts_with('.'));
    names
        .iter_mut()
        .for_each(|n| n.truncate(n.len() - ".sid".len()));
    names.sort();
    names.drain(..names.len().saturating_sub(KEPT));
    let mut changed = store.keys().any(|n| !names.contains(n));
    for name in &names {
        let Some(entry) = store.get_mut(name).filter(|e| {
            e.units.is_some() && (e.minutes.is_none() || e.ready.is_empty() || e.sid.is_empty())
        }) else {
            continue;
        };
        if entry.minutes.is_none() {
            entry.minutes = took(&answers.join(name)); // kept before their minutes were: once each
            changed |= entry.minutes.is_some();
        }
        if entry.ready.is_empty() || entry.sid.is_empty() {
            changed |= fill(kept, &answers.join(name), entry); // and before their lane and result were
        }
    }
    let mut read = 0;
    let fresh: Vec<&String> = names
        .iter()
        .rev()
        .filter(|n| !store.contains_key(*n))
        .collect();
    for name in fresh {
        if read >= NEW {
            break;
        }
        let Some(entry) = read_build(kept, tools, claude, &answers.join(name), now) else {
            continue;
        };
        read += usize::from(entry.units.is_some());
        store.insert(name.clone(), entry);
        changed = true;
    }
    if changed {
        store.retain(|n, _| names.contains(n));
        // the window, /progress and the runners' reads all write it: each through a temp file of its own
        super::kept::save(
            &state.join(".board-build-costs.json"),
            &serde_json::to_string(&store).unwrap_or_default(),
        );
    }
    let built = |e: &Entry| {
        Some(Built {
            units: e.units?,
            size: e.size.clone(),
            kind: e.kind.clone(),
            minutes: e.minutes,
            lane: e.lane.clone(),
            ready: e.ready.clone(),
            sid: e.sid.clone(),
        })
    };
    names
        .iter()
        .filter_map(|n| store.get(n))
        .filter_map(built)
        .collect()
}

/// The builds like an item, the closest first: of its size and kind, of its size, all
fn like(b: &Built, size: &str, kind: &str, level: usize) -> bool {
    match level {
        0 => !size.is_empty() && b.size == size && b.kind == kind,
        1 => !size.is_empty() && b.size == size,
        _ => true,
    }
}

/// The middle of the last 10 of `xs`; none for no value
fn middle(xs: Vec<f64>) -> Option<f64> {
    let last = &xs[xs.len().saturating_sub(LAST)..];
    (!last.is_empty()).then(|| ShipTimes::median(last))
}

/// What an item of that size and kind is expected to cost, M units: the middle own cost of the last 10 builds of its size and
/// kind, else of its size, else of all; none with no build to go by
pub fn expected(builds: &[Built], size: &str, kind: &str) -> Option<f64> {
    (0..3)
        .find_map(|level| {
            middle(
                builds
                    .iter()
                    .filter(|b| like(b, size, kind, level))
                    .map(|b| b.units)
                    .collect(),
            )
        })
        .map(|m| round(m, 2))
}

/// How long an item of that size and kind is expected to take, minutes: the middle of the last 10 builds of its size and
/// kind, else of its size, never of all (an M is not an S); none with none
pub fn minutes_of(builds: &[Built], size: &str, kind: &str) -> Option<f64> {
    let timed = |level| {
        middle(
            builds
                .iter()
                .filter(|b| like(b, size, kind, level))
                .filter_map(|b| b.minutes)
                .collect(),
        )
    };
    (0..2).find_map(timed).map(|m| round(m, 0))
}

/// Puts on each row of a lane what it is expected to cost and take: `cost` (M units), `window_pct` (that over the 5-hour
/// window's unit, to a tenth) and `minutes` (else the runner's `usual` build); the row being built also what its session spent
/// so far and how long it ran
pub fn price(
    rows: &mut [QueueRow],
    built: &[Built],
    usual: Option<f64>,
    unit: Option<f64>,
    building: Option<&Building>,
) {
    for row in rows.iter_mut() {
        let (size, kind) = (
            row.size.map_or("", Size::word),
            row.kind.as_ref().map_or("", Kind::word),
        );
        row.cost = expected(built, size, kind);
        row.window_pct = row
            .cost
            .zip(unit)
            .map(|(cost, unit)| window_pct(cost, unit));
        row.minutes = minutes_of(built, size, kind)
            .or(usual)
            .filter(|m| *m != 0.0);
        if let (true, Some(b)) = (row.building, building) {
            row.spent = match b.cost {
                Ok(Cost::Units(u)) => Some(u),
                _ => None,
            };
            row.ran = Some(b.ran);
        }
    }
}
