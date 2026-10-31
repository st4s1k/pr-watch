// What the cards say, picked from the read (`run-queue.sh progress --json`, the terminal board's own read): a lane
// gathered from its parts, and the small getters every card uses.
use crate::reader::done::LaneDone;
use crate::reader::holds::Holds;
use crate::reader::items::Listed;
use crate::reader::later::LaterRow;
use crate::reader::parked::ParkedRow;
use crate::reader::quota::Quota;
use crate::reader::sessions::{RunnerSession, Sessions};
use crate::reader::settings::Settings;
use crate::reader::waiting::Waiting;
use crate::reader::watchdog::Watchdog;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

pub fn count(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or(0)
}

pub fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.0)
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// A path of [x, y] points, as the read's series and the chart's numbers give them
pub fn points(v: &Value) -> Vec<[f64; 2]> {
    list(v)
        .iter()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .collect()
}

/// [x, y] when the read gives one
pub fn point(v: &Value) -> Option<[f64; 2]> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}

/// One lane: its key, its heading's key and its name, its runner, what it builds or ships, its queue, its parked, its
/// later and its done
pub struct Lane<'a> {
    pub key: &'static str,
    pub title: &'static str,
    pub name: &'static str,
    pub runner: &'a Value,
    pub flight: &'a Value,
    pub ship: &'a Value,
    pub queue: &'a Value,
    pub parked: Listed<ParkedRow>,
    pub later: Listed<LaterRow>,
    pub done: LaneDone,
}

/// A lane's Done as the reader made it (reader/done.rs): an unread or odd one is an Err, never an empty list
fn done_of(r: &Value, key: &str) -> LaneDone {
    match &r["done"][key] {
        Value::Null => Err("not read".into()),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(e.to_string())),
    }
}

/// A lane's Parked or Later rows as the reader made them (reader/parked.rs, later.rs): a lane the reader did not make is
/// an empty one, an odd one a red line
fn listed<T: DeserializeOwned>(r: &Value, what: &str, key: &str) -> Listed<T> {
    match &r[what][key] {
        Value::Null => Listed::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Listed { rows: vec![], bad: vec![format!("{what}: {e}")] }),
    }
}

/// The Waiting card's rows as the reader made them (reader/waiting.rs); the default before it is made
pub fn waiting(r: &Value) -> Waiting {
    match &r["waiting"] {
        Value::Null => Waiting::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| {
            let why = format!("waiting: {e}");
            Waiting { inbox: Err(why.clone()), groom: Err(why.clone()), needs: Err(why.clone()), docs: Err(why) }
        }),
    }
}

/// What the reader made under `key` (reader/mod.rs); the type's default before it is made
fn typed<T: DeserializeOwned + Default>(r: &Value, key: &str) -> T {
    match &r[key] {
        Value::Null => T::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_default(),
    }
}

/// The pauses, each runner's "pause here" and the Stop (reader/holds.rs): nothing held before they are made
pub fn holds(r: &Value) -> Holds {
    typed(r, "holds")
}

/// The runners' settings, the switches and the model rows (reader/settings.rs): the runners' own defaults before they are made
pub fn settings(r: &Value) -> Settings {
    typed(r, "settings")
}

/// The watchdog (reader/watchdog.rs): not read before it is made, and one that is odd says so
pub fn watchdog(r: &Value) -> Watchdog {
    match &r["watchdog"] {
        Value::Null => Watchdog::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Watchdog { running: Err(format!("watchdog: {e}")), ..Watchdog::default() }),
    }
}

/// Antigravity's quota as the last run of agy gave it (reader/quota.rs): None before the first
pub fn quota(r: &Value) -> Option<Result<Quota, String>> {
    match &r["quota"] {
        Value::Null => None,
        v => Some(serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(format!("quota: {e}")))),
    }
}

/// The five lanes in the board's order. The features runner keeps its parts at the read's top; every lane's Done is
/// read the same way, from `r.done`
pub fn lanes(r: &Value) -> Vec<Lane<'_>> {
    let lane = |key, title, name, part: &'static str| {
        let own = if key == "queue" { r } else { &r[part] };
        Lane {
            key,
            title,
            name,
            runner: &own["runner"],
            flight: &own["flight"],
            ship: &own["ship"],
            queue: &own["queue"],
            parked: listed(r, "parked", key),
            later: listed(r, "later", key),
            done: done_of(r, key),
        }
    };
    vec![
        lane("queue", "FEATURES", "Features", ""),
        lane("bugs", "BUGS", "Bugs", "bugs"),
        lane("testfix", "TESTS", "Tests", "testfix"),
        lane("tools", "TOOLS", "Tools", "tools"),
        lane("rust", "RUST", "Rust", "rust"),
    ]
}

/// When a paused lane's builds go on ("07:26"), else when the gate looks again; "" while it is not paused
pub fn goes_on<'a>(lane: &Lane<'a>) -> &'a str {
    let p = &lane.runner["paused"];
    Some(text(p, "until")).filter(|t| !t.is_empty()).unwrap_or(text(p, "next_look"))
}

/// What a lane the usage gate pauses waits for: "goes on 07:26", else "looks again 06:20" when the gate names no time
pub fn gate_wait(lane: &Lane) -> Option<String> {
    let p = &lane.runner["paused"];
    match (text(p, "until"), text(p, "next_look")) {
        ("", "") => None,
        ("", look) => Some(format!("looks again {look}")),
        (until, _) => Some(format!("goes on {until}")),
    }
}

/// When the builds go on, while a lane waits for the gate: the first lane's time ("" when none waits)
pub fn next_build(r: &Value) -> String {
    let all = lanes(r);
    let at = |key| all.iter().map(|l| text(&l.runner["paused"], key)).find(|t| !t.is_empty());
    at("until").or_else(|| at("next_look")).unwrap_or("").to_string()
}

/// The Sessions card as the reader made it (reader/sessions.rs): not made yet is an empty one, an odd one a red line
pub fn sessions(r: &Value) -> Sessions {
    match &r["sessions"] {
        Value::Null => Sessions::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Sessions { bad: vec![format!("Sessions: {e}")], ..Sessions::default() }),
    }
}

/// The Log card's lines (reader/loglines.rs): an error when they were not made
pub fn log(r: &Value) -> Result<Vec<String>, String> {
    match &r["log"] {
        Value::Null => Err("not read".into()),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(format!("log: {e}"))),
    }
}

/// A runner's session, when one runs: the one whose lane is the runner's (the features runner's has none)
pub fn runner_session(r: &Value, lane: &str) -> Option<RunnerSession> {
    let own = if lane == "queue" { "" } else { lane };
    sessions(r).runner.into_iter().find(|s| s.lane == own)
}

/// A lane's folder in dev/queue (the features lane's is app, the tests lane's tests)
pub fn folder(lane: &str) -> &str {
    match lane {
        "queue" => "app",
        "testfix" => "tests",
        other => other,
    }
}
