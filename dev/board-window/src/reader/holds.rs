// The pause, each runner's pause and "pause here" and the Stop, from the hold files in state/ (it was
// devboard/hooks/reader/holds.ts, usage.ts's held, lanePauses and pauseAts, and stop.ts), as one typed `Holds`. The files
// of before the move to the ids are read too. A time it cannot read is an error, drawn red: never a default (the read in
// Rust, part 3).
use super::{hm_of, record, Kept};
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const ALL: &str = "all";
/// The runners and the tests job: (id, state name); the runners come first
pub(crate) const PAUSE_ROWS: [(&str, &str); 6] = [
    ("app", "queue"),
    ("bugs", "bugs"),
    ("tests", "testfix"),
    ("tools", "tools"),
    ("refactor", "refactor"),
    ("suite", "tests"),
];
pub(crate) const RUNNERS: usize = 5;
/// The jobs that pause on their own, the five Claude jobs and the release cut and the systems check (the tests job's Pause is
/// its lane's): (hold id, job key). The triage is held under the errors loop's id
pub(crate) const JOB_PAUSES: [(&str, &str); 7] = [
    ("groom", "groom"),
    ("docsweep", "docsweep"),
    ("doctor", "doctor"),
    ("errors", "triage"),
    ("finder", "finder"),
    ("release", "release"),
    ("systems", "systems"),
];

/// The hold id a job's Pause writes in holds.json, by its job key
pub(crate) fn pause_id(job_key: &str) -> &'static str {
    JOB_PAUSES
        .iter()
        .find(|(_, key)| *key == job_key)
        .map_or("", |(id, _)| *id)
}

/// A time as "HH:MM", or why it is none
pub type At = Result<String, String>;

/// Who pauses the runners
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum By {
    #[default]
    You,
    Network,
}

/// The runners' pause: by you, or by the health check; since when, and what the network check waits for
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pause {
    pub by: By,
    pub since: At,
    pub waiting_for: Vec<String>,
}

/// How the board's Stop stops
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum How {
    #[default]
    Now,
    After,
}

/// The board's Stop: how, since when, what it waits for, when it ended ("" for none)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Stop {
    pub how: How,
    pub since: String,
    pub waits: String,
    pub ended: String,
}

/// Every hold: the pause, each runner's and the tests job's own pause (by its state name: queue, bugs, testfix, tools,
/// refactor, tests), each job's own pause (by its job key: groom, docsweep, doctor, triage), each runner's "pause here" title (by state name), each runner's own stop after its item (by state name,
/// with why: "" when you stopped it, else the rule that did), and the Stop
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Holds {
    pub pause: Option<Pause>,
    pub lanes: BTreeMap<String, At>,
    #[serde(default)]
    pub jobs: BTreeMap<String, At>,
    pub here: BTreeMap<String, String>,
    #[serde(default)]
    pub stops: BTreeMap<String, String>,
    pub stop: Option<Stop>,
    /// By lane key ("bugs", "refactor"), the ids queued at the last release (`freeze` in the lane's file): the next release waits
    /// for them; no entry: no list yet
    #[serde(default)]
    pub freeze: BTreeMap<String, Vec<String>>,
    /// What it could not read in holds.json (not JSON, or a paused value that is no text)
    #[serde(default)]
    pub bad: Vec<String>,
    /// The lanes (by id: app, bugs, tests, tools, refactor, suite, errors, health) and the watchdog (`watchdog`) you switched off
    /// (`prw-dev run stop-tests`, `stop-errors`, `unwatch`): the watchdog leaves them be
    #[serde(default)]
    pub off: Vec<String>,
    /// The lanes (by id) whose runner now sleeps in the usage gate's wait: its "waiting" mark says "paused by the usage gate"
    #[serde(default)]
    pub gate_wait: Vec<String>,
}

impl Holds {
    /// The index of the first of these ids that was not queued at the last release (the lane's `freeze` list); none with no list
    pub fn left_out(&self, lane: &str, ids: &[&str]) -> Option<usize> {
        let listed = self.freeze.get(lane)?;
        ids.iter().position(|id| !listed.iter().any(|l| l == id))
    }
    /// The lines for the header's "N not read": each time it could not read
    pub fn unread(&self) -> Vec<String> {
        let times = self
            .pause
            .iter()
            .map(|p| &p.since)
            .chain(self.lanes.values())
            .chain(self.jobs.values());
        let times = times.filter_map(|at| at.as_ref().err());
        times
            .chain(&self.bad)
            .map(|why| format!("Runners: {why}"))
            .collect()
    }

    /// Since when that job is paused by you: its own Pause, else the top Pause; none when it runs. The tests job's Pause is its
    /// lane's (`tests`), the others' are in `jobs`
    pub fn job_paused(&self, key: &str) -> Option<&At> {
        let own = if key == "tests" {
            self.lanes.get(key)
        } else {
            self.jobs.get(key)
        };
        own.or_else(|| {
            self.pause
                .as_ref()
                .filter(|p| p.by == By::You)
                .map(|p| &p.since)
        })
    }
}

/// Who is paused by you: lane id (or "all") → the time written there, and the file it came from (for the red words)
type Paused = BTreeMap<String, (String, String)>;

fn paused(kept: &mut Kept, state: &Path, moved: bool, bad: &mut Vec<String>) -> Paused {
    let mut paused = Paused::new();
    let mut text = |name: &str| kept.read(&state.join(name));
    if let Some(file) = text("holds.json") {
        match serde_json::from_str::<Value>(&file) {
            Err(e) => bad.push(format!("state/holds.json does not parse: {e}")),
            Ok(json) => {
                for (k, v) in record(json.get("paused")) {
                    match v.as_str() {
                        Some(v) => {
                            paused.insert(k, (v.to_string(), "state/holds.json".into()));
                        }
                        None => bad.push(format!("state/holds.json: paused {k} {v} is not a time")),
                    }
                }
            }
        }
    }
    if let Some(t) = text("PAUSED") {
        paused
            .entry(ALL.into())
            .or_insert((t.trim().into(), "state/PAUSED".into()));
    }
    for (id, name) in PAUSE_ROWS {
        let file = format!("PAUSED-{}", if moved { id } else { name });
        if let Some(t) = text(&file) {
            paused
                .entry(id.into())
                .or_insert((t.trim().into(), format!("state/{file}")));
        }
    }
    paused
}

/// When the tools runner's build was paused: the top Pause or its own, the earlier, as the runners wrote it; none when neither
/// holds. A stage that is paused stops counting there (the maintainer, 2026-10-17: "build is paused why does it show 1178 min
/// building?")
pub(crate) fn tools_paused_at(kept: &mut Kept, state: &Path) -> Option<jiff::Timestamp> {
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let held = paused(kept, state, moved, &mut vec![]);
    [ALL, "tools"]
        .iter()
        .filter_map(|id| iso(&held.get(*id)?.0))
        .min()
}

/// "HH:MM" of this Mac's time now
pub(crate) fn now_hm() -> String {
    jiff::Zoned::now().strftime("%H:%M").to_string()
}

/// "HH:MM" of a stamp, with its day before it ("11-02 12:30") when that is not the day of `now`
fn day_and_hm(stamp: &str, now: &jiff::Zoned) -> String {
    let date = stamp.chars().take(10).collect::<String>().replace(' ', "T");
    if date == now.strftime("%Y-%m-%d").to_string() {
        hm_of(stamp)
    } else {
        format!(
            "{} {}",
            date.chars().skip(5).collect::<String>(),
            hm_of(stamp)
        )
    }
}

/// Since when a hold written as `value` in `file`: its "HH:MM"; an empty file is now (as node reads it); a time it cannot
/// read is an error naming the file and the value
fn since((value, file): &(String, String), now: &jiff::Zoned) -> Result<String, Error> {
    if value.is_empty() {
        return Ok(now.strftime("%H:%M").to_string());
    }
    match iso(value) {
        Some(_) => Ok(day_and_hm(value, now)),
        None => Err(Error::Unread(format!(
            "{file}: paused \"{value}\" is not a time"
        ))),
    }
}

/// A time as the runners write it ("2026-10-30T06:18:44", with a zone or without), None when it is none
pub(crate) fn iso(text: &str) -> Option<jiff::Timestamp> {
    let s = text.trim().replace(' ', "T");
    if let Ok(t) = s.parse::<jiff::Timestamp>() {
        return Some(t);
    }
    let s = if s.len() == 16 { format!("{s}:00") } else { s };
    s.parse::<jiff::civil::DateTime>()
        .ok()?
        .to_zoned(jiff::tz::TimeZone::system())
        .ok()
        .map(|z| z.timestamp())
}

/// The runners' pause: by you, or by the health check (a health.json younger than 5 min that is not green); None when neither
fn pause(kept: &mut Kept, state: &Path, paused: &Paused, now: &jiff::Zoned) -> Option<Pause> {
    let h = record(kept.json(&state.join("health.json")).as_ref());
    let fresh = h
        .get("at")
        .and_then(Value::as_str)
        .and_then(iso)
        .is_some_and(|at| (now.timestamp() - at).get_seconds() < 300);
    let red: Vec<String> = match (
        fresh
            && h.get("green")
                .is_none_or(|g| g.is_null() || g == &json!(false) || g == &json!(0)),
        h.get("failing"),
    ) {
        (true, Some(Value::Array(f))) => f
            .iter()
            .map(|x| x.as_str().map_or(x.to_string(), String::from))
            .collect(),
        _ => vec![],
    };
    if let Some(at) = paused.get(ALL) {
        return Some(Pause {
            by: By::You,
            since: since(at, now).map_err(|why| why.to_string()),
            waiting_for: red,
        });
    }
    if red.is_empty() {
        return None;
    }
    let red_since = h.get("red_since").and_then(Value::as_str).unwrap_or("");
    Some(Pause {
        by: By::Network,
        since: Ok(hm_of(red_since)),
        waiting_for: red,
    })
}

/// Each runner's "pause here": the title it waits before (its lane file's mark, else the file of before)
fn here(kept: &mut Kept, state: &Path, moved: bool) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        let file = format!("lane-{}.json", if moved { id } else { name });
        let mark = kept.json(&state.join(file)).and_then(|j| {
            j.get("pause-here")
                .and_then(Value::as_str)
                .map(String::from)
        });
        let title = mark
            .filter(|m| !m.is_empty())
            .or_else(|| kept.read(&state.join(format!("PAUSE-AT-{name}"))))
            .unwrap_or_default();
        if !title.trim().is_empty() {
            out.insert((*name).into(), title.trim().into());
        }
    }
    out
}

/// Each runner stopped after its item (by state name): holds.json's "stopped" (by lane id, its why) and the old STOP and
/// STOP-<state> files (no why), as holds.ts's held() read them
fn stops(kept: &mut Kept, state: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let json = kept.json(&state.join("holds.json"));
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        if let Some(v) = record(json.as_ref().and_then(|j| j.get("stopped"))).get(*id) {
            out.insert(
                (*name).to_string(),
                v.get("why")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            );
        }
        let file = if *name == "queue" {
            "STOP".to_string()
        } else {
            format!("STOP-{name}")
        };
        if kept.read(&state.join(file)).is_some() {
            out.entry((*name).to_string()).or_default();
        }
    }
    out
}

/// The board's Stop: how, since when, what it waits for, when it ended; None when not stopped
fn stop(kept: &mut Kept, state: &Path) -> Option<Stop> {
    let text = kept.read(&state.join("STOPPED"))?;
    let lines: Vec<&str> = text.lines().collect();
    let first: Vec<&str> = lines.first().copied().unwrap_or("").split(' ').collect();
    let after = |p: &str| lines.iter().filter_map(|l| l.strip_prefix(p)).next_back();
    let ended = after("ended ");
    let waits = if ended.is_some() {
        ""
    } else {
        after("waits: ").unwrap_or("")
    };
    Some(Stop {
        how: if first.last() == Some(&"after") {
            How::After
        } else {
            How::Now
        },
        since: hm_of(first[0]),
        waits: waits.into(),
        ended: ended.map(hm_of).unwrap_or_default(),
    })
}

/// The items a release waits for: the `freeze` list in each lane's file
fn freeze(kept: &mut Kept, state: &Path) -> BTreeMap<String, Vec<String>> {
    let mut lists = BTreeMap::new();
    for lane in crate::ship::freeze::LISTS {
        let Some(json) =
            kept.json(&state.join(crate::cmds::lanemark::LaneMark::file_name(state, lane)))
        else {
            continue;
        };
        if let Some(ids) = json.get("freeze").and_then(|v| v.as_array()) {
            lists.insert(
                lane.to_string(),
                ids.iter()
                    .filter_map(|id| id.as_str().map(String::from))
                    .collect(),
            );
        }
    }
    lists
}

/// What `prw-dev run` writes to holds.json's "waiting" when you switch a lane or the watchdog off
pub(crate) const OFF_WHY: &str = "switched off: start turns it on";

/// The old marks of a lane or the watchdog switched off: `.off-<tmux session>`, still read for one release
const OFF_FILES: [(&str, &str); 9] = [
    ("app", "pr-watch-queue"),
    ("bugs", "pr-watch-bugs"),
    ("tests", "pr-watch-testfix"),
    ("tools", "pr-watch-tools-runner"),
    ("refactor", "pr-watch-refactor"),
    ("suite", "pr-watch-tests"),
    ("errors", "pr-watch-errors"),
    ("health", "pr-watch-health"),
    ("watchdog", "pr-watch-watchdog"),
];

/// What you switched off: holds.json's "waiting" with the off words, and the old `.off-` files
fn off(kept: &mut Kept, state: &Path) -> Vec<String> {
    let json = kept.json(&state.join("holds.json"));
    let mut out: Vec<String> = record(json.as_ref().and_then(|j| j.get("waiting")))
        .into_iter()
        .filter(|(_, why)| why.as_str() == Some(OFF_WHY))
        .map(|(id, _)| id)
        .collect();
    for (id, tmux) in OFF_FILES {
        if !out.iter().any(|o| o == id) && kept.read(&state.join(format!(".off-{tmux}"))).is_some()
        {
            out.push(id.to_string());
        }
    }
    out.sort();
    out
}

/// The lanes whose runner sleeps in the gate's wait (the words loops/pass.rs `gate_wait` marks it with)
fn gate_wait(kept: &mut Kept, state: &Path) -> Vec<String> {
    let json = kept.json(&state.join("holds.json"));
    record(json.as_ref().and_then(|j| j.get("waiting")))
        .into_iter()
        .filter(|(_, why)| {
            why.as_str()
                .is_some_and(|t| t.starts_with("paused by the usage gate"))
        })
        .map(|(id, _)| id)
        .collect()
}

/// Every hold, from the files in `state`
pub fn read(kept: &mut Kept, state: &Path) -> Holds {
    read_at(kept, state, &jiff::Zoned::now())
}

/// The same as of `now`
pub fn read_at(kept: &mut Kept, state: &Path, now: &jiff::Zoned) -> Holds {
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let mut bad = vec![];
    let held = paused(kept, state, moved, &mut bad);
    let lanes = PAUSE_ROWS
        .iter()
        .filter_map(|(id, name)| {
            Some((
                (*name).to_string(),
                since(held.get(*id)?, now).map_err(|why| why.to_string()),
            ))
        })
        .collect();
    let jobs = JOB_PAUSES
        .iter()
        .filter_map(|(id, key)| {
            Some((
                (*key).to_string(),
                since(held.get(*id)?, now).map_err(|why| why.to_string()),
            ))
        })
        .collect();
    Holds {
        pause: pause(kept, state, &held, now),
        lanes,
        jobs,
        here: here(kept, state, moved),
        stops: stops(kept, state),
        stop: stop(kept, state),
        freeze: freeze(kept, state),
        bad,
        off: off(kept, state),
        gate_wait: gate_wait(kept, state),
    }
}
