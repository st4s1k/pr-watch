use super::{hm_of, record, Kept};
use crate::watchdog::pressure::PROC_WHY;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const ALL: &str = "all";
pub(crate) const PAUSE_ROWS: [(&str, &str); 6] = [
    ("app", "queue"),
    ("bugs", "bugs"),
    ("tests", "testfix"),
    ("tools", "tools"),
    ("refactor", "refactor"),
    ("suite", "tests"),
];
pub(crate) const RUNNERS: usize = 5;
pub(crate) const JOB_PAUSES: [(&str, &str); 10] = [
    ("groom", "groom"),
    ("dig", "dig"),
    ("docsweep", "docsweep"),
    ("docsfull", "docsfull"),
    ("doctor", "doctor"),
    ("errors", "triage"),
    ("finder", "finder"),
    ("optimizer", "optimizer"),
    ("release", "release"),
    ("systems", "systems"),
];

pub(crate) fn pause_id(job_key: &str) -> &'static str {
    JOB_PAUSES
        .iter()
        .find(|(_, key)| *key == job_key)
        .map_or("", |(id, _)| *id)
}

pub type At = Result<String, String>;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum By {
    #[default]
    You,
    Network,
    Watchdog,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pause {
    pub by: By,
    pub since: At,
    pub waiting_for: Vec<String>,
    #[serde(default)]
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum How {
    #[default]
    Now,
    After,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Stop {
    pub how: How,
    pub since: String,
    pub waits: String,
    pub ended: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Holds {
    pub pause: Option<Pause>,
    pub lanes: BTreeMap<String, At>,
    #[serde(default)]
    pub lane_why: BTreeMap<String, String>,
    #[serde(default)]
    pub jobs: BTreeMap<String, At>,
    #[serde(default)]
    pub job_why: BTreeMap<String, String>,
    pub here: BTreeMap<String, String>,
    #[serde(default)]
    pub here_why: BTreeMap<String, String>,
    #[serde(default)]
    pub stops: BTreeMap<String, String>,
    #[serde(default)]
    pub stop_by_you: Vec<String>,
    pub stop: Option<Stop>,
    #[serde(default)]
    pub freeze: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub bad: Vec<String>,
    #[serde(default)]
    pub off: Vec<String>,
    #[serde(default)]
    pub gate_wait: Vec<String>,
    #[serde(default)]
    pub waiting: BTreeMap<String, String>,
}

impl Holds {
    pub fn left_out(&self, lane: &str, ids: &[&str]) -> Option<usize> {
        let listed = self.freeze.get(lane)?;
        ids.iter().position(|id| !listed.iter().any(|l| l == id))
    }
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

    pub fn by_you(&self, key: &str) -> Option<&At> {
        self.lanes.get(key).or_else(|| {
            self.pause
                .as_ref()
                .filter(|p| p.by != By::Network)
                .map(|p| &p.since)
        })
    }

    pub fn who(&self, key: &str) -> &'static str {
        let own = self.lanes.contains_key(key) || self.jobs.contains_key(key);
        let watchdog = self.pause.as_ref().is_some_and(|p| p.by == By::Watchdog);
        if watchdog && !own {
            "the watchdog"
        } else {
            "you"
        }
    }

    pub fn why_by_you(&self, key: &str) -> &str {
        if self.lanes.contains_key(key) {
            return self.lane_why.get(key).map_or("", String::as_str);
        }
        self.pause
            .as_ref()
            .filter(|p| p.by != By::Network)
            .map_or("", |p| p.why.as_str())
    }

    pub fn job_why(&self, key: &str) -> &str {
        if key == "tests" && self.lanes.contains_key(key) {
            return self.lane_why.get(key).map_or("", String::as_str);
        }
        if key != "tests" && self.jobs.contains_key(key) {
            return self.job_why.get(key).map_or("", String::as_str);
        }
        self.pause
            .as_ref()
            .filter(|p| p.by != By::Network)
            .map_or("", |p| p.why.as_str())
    }

    pub fn here_why(&self, key: &str) -> &str {
        self.here_why.get(key).map_or("", String::as_str)
    }

    pub fn stop_why(&self, key: &str) -> &str {
        self.stops.get(key).map_or("", String::as_str)
    }

    pub fn stopped_by_you(&self, key: &str) -> bool {
        self.stop_by_you.iter().any(|k| k == key)
    }

    pub fn restarting(&self, key: &str) -> bool {
        !self.stopped_by_you(key)
            && self
                .stops
                .get(key)
                .is_some_and(|why| why == crate::control::restart::RESTART_WHY)
    }

    pub fn paused_line(&self) -> Option<String> {
        let rows: [(&str, &[&str]); 5] = [
            ("Bugs", &["bugs"]),
            ("Refactor", &["refactor"]),
            ("App", &["queue"]),
            ("Tests", &["testfix"]),
            ("Tools", &["tools"]),
        ];
        let held: Vec<(&str, &At, &str)> = rows
            .iter()
            .filter_map(|(name, keys)| {
                keys.iter()
                    .find_map(|k| Some((*name, self.by_you(k)?, self.who(k))))
            })
            .collect();
        let lines: Vec<String> = ["the watchdog", "you"]
            .iter()
            .filter_map(|&who| {
                let of: Vec<_> = held.iter().filter(|h| h.2 == who).collect();
                match of.as_slice() {
                    [] => None,
                    [(name, Ok(since), _)] => Some(format!("{name} paused by {who} since {since}")),
                    many => {
                        let names: Vec<&str> = many.iter().map(|h| h.0).collect();
                        Some(format!("{} paused by {who}", names.join(", ")))
                    }
                }
            })
            .collect();
        (!lines.is_empty()).then(|| lines.join("; "))
    }

    pub fn wait_of(&self, key: &str) -> Option<&str> {
        let found = if let Some(worker) = crate::control::worker::LaneWorker::of_key(key) {
            self.waiting
                .get(key)
                .or_else(|| self.waiting.get(&format!("{}{}", worker.row.0, worker.n)))
        } else {
            self.waiting
                .get(&crate::control::id_of(key))
                .or_else(|| self.waiting.get(key))
        };
        found
            .map(String::as_str)
            .filter(|w| !w.is_empty() && *w != OFF_WHY)
    }

    pub fn job_paused(&self, key: &str) -> Option<&At> {
        let own = if key == "tests" {
            self.lanes.get(key)
        } else {
            self.jobs.get(key)
        };
        own.or_else(|| {
            self.pause
                .as_ref()
                .filter(|p| p.by != By::Network)
                .map(|p| &p.since)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PausedBy {
    since: String,
    why: String,
    file: String,
}

type Paused = BTreeMap<String, PausedBy>;

fn paused(kept: &mut Kept, state: &Path, moved: bool, bad: &mut Vec<String>) -> Paused {
    let mut paused = Paused::new();
    let mut text = |name: &str| kept.read(&state.join(name));
    if let Some(file) = text("holds.json") {
        match serde_json::from_str::<Value>(&file) {
            Err(e) => bad.push(format!("state/holds.json does not parse: {e}")),
            Ok(json) => {
                for (k, v) in record(json.get("paused")) {
                    if let Some(at) = v.as_str() {
                        paused.insert(
                            k,
                            PausedBy {
                                since: at.to_string(),
                                why: String::new(),
                                file: "state/holds.json".into(),
                            },
                        );
                    } else if let Some(at) = v.get("at").and_then(Value::as_str) {
                        let why = v
                            .get("why")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        paused.insert(
                            k,
                            PausedBy {
                                since: at.to_string(),
                                why,
                                file: "state/holds.json".into(),
                            },
                        );
                    } else {
                        bad.push(format!("state/holds.json: paused {k} {v} is not a time"));
                    }
                }
            }
        }
    }
    if let Some(t) = text("PAUSED") {
        paused.entry(ALL.into()).or_insert(PausedBy {
            since: t.trim().into(),
            why: String::new(),
            file: "state/PAUSED".into(),
        });
    }
    for (id, name) in PAUSE_ROWS {
        let file = format!("PAUSED-{}", if moved { id } else { name });
        if let Some(t) = text(&file) {
            paused.entry(id.into()).or_insert(PausedBy {
                since: t.trim().into(),
                why: String::new(),
                file: format!("state/{file}"),
            });
        }
    }
    paused
}

pub(crate) fn tools_paused_at(kept: &mut Kept, state: &Path) -> Option<jiff::Timestamp> {
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let held = paused(kept, state, moved, &mut vec![]);
    [ALL, "tools"]
        .iter()
        .filter_map(|id| iso(&held.get(*id)?.since))
        .min()
}

pub(crate) fn now_hm() -> String {
    jiff::Zoned::now().strftime("%H:%M").to_string()
}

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

fn since(paused: &PausedBy, now: &jiff::Zoned) -> Result<String, Error> {
    let PausedBy {
        since: value, file, ..
    } = paused;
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
            by: if at.why == PROC_WHY {
                By::Watchdog
            } else {
                By::You
            },
            since: since(at, now).map_err(|why| why.to_string()),
            waiting_for: red,
            why: at.why.clone(),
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
        why: String::new(),
    })
}

fn here(
    kept: &mut Kept,
    state: &Path,
    moved: bool,
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut out = BTreeMap::new();
    let mut whys = BTreeMap::new();
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        let file = format!("lane-{}.json", if moved { id } else { name });
        let mark = kept.json(&state.join(file)).and_then(|j| {
            let v = j.get("pause-here")?;
            if let Some(at) = v.as_str() {
                Some((at.to_string(), String::new()))
            } else {
                let at = v.get("at").and_then(Value::as_str)?;
                let why = v
                    .get("why")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                Some((at.to_string(), why))
            }
        });
        let (title, why) = match mark {
            Some((at, why)) if !at.is_empty() => (at, why),
            _ => (
                kept.read(&state.join(format!("PAUSE-AT-{name}")))
                    .unwrap_or_default(),
                String::new(),
            ),
        };
        if !title.trim().is_empty() {
            out.insert((*name).into(), title.trim().into());
            if !why.is_empty() {
                whys.insert((*name).into(), why);
            }
        }
    }
    (out, whys)
}

fn stops(kept: &mut Kept, state: &Path) -> (BTreeMap<String, String>, Vec<String>) {
    let mut out = BTreeMap::new();
    let mut by_you = vec![];
    let json = kept.json(&state.join("holds.json"));
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        if let Some(v) = record(json.as_ref().and_then(|j| j.get("stopped"))).get(*id) {
            let why = v
                .get("why")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let yours = match v.get("by").and_then(Value::as_str) {
                Some(by) => by == "you",
                None => why != crate::control::restart::RESTART_WHY,
            };
            out.insert((*name).to_string(), why);
            if yours {
                by_you.push((*name).to_string());
            }
        }
        let file = if *name == "queue" {
            "STOP".to_string()
        } else {
            format!("STOP-{name}")
        };
        if kept.read(&state.join(file)).is_some() && !out.contains_key(*name) {
            out.insert((*name).to_string(), String::new());
            by_you.push((*name).to_string());
        }
    }
    (out, by_you)
}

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

pub(crate) const OFF_WHY: &str = "switched off: start turns it on";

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

fn waiting(kept: &mut Kept, state: &Path) -> BTreeMap<String, String> {
    let json = kept.json(&state.join("holds.json"));
    record(json.as_ref().and_then(|j| j.get("waiting")))
        .into_iter()
        .filter_map(|(id, why)| {
            let text = why.as_str()?.trim();
            (!text.is_empty()).then(|| (id, text.to_string()))
        })
        .collect()
}

pub fn read(kept: &mut Kept, state: &Path) -> Holds {
    read_at(kept, state, &jiff::Zoned::now())
}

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
    let lane_why = PAUSE_ROWS
        .iter()
        .filter_map(|(id, name)| {
            let why = &held.get(*id)?.why;
            (!why.is_empty()).then(|| ((*name).to_string(), why.clone()))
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
    let job_why = JOB_PAUSES
        .iter()
        .filter_map(|(id, key)| {
            let why = &held.get(*id)?.why;
            (!why.is_empty()).then(|| ((*key).to_string(), why.clone()))
        })
        .collect();
    let (here, here_why) = here(kept, state, moved);
    let (stops, stop_by_you) = stops(kept, state);
    Holds {
        pause: pause(kept, state, &held, now),
        lanes,
        lane_why,
        jobs,
        job_why,
        here,
        here_why,
        stops,
        stop_by_you,
        stop: stop(kept, state),
        freeze: freeze(kept, state),
        bad,
        off: off(kept, state),
        gate_wait: gate_wait(kept, state),
        waiting: waiting(kept, state),
    }
}
