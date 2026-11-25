// What the cards say, picked from the read (reader/, made by the window itself; /progress prints it too, progress/): a lane
// gathered from its parts, and the small getters every card uses.
use crate::control::builder::LaneBuilder;
use crate::gatewords::GateWords;
use crate::reader::done::LaneDone;
use crate::reader::errors::Errors;
use crate::reader::flight::InFlight;
use crate::reader::gateheld::GatePause;
use crate::reader::holds::Holds;
use crate::reader::items::Listed;
use crate::reader::jobrows::{self, Job};
use crate::reader::later::LaterRow;
use crate::reader::originlock::BuildLock;
use crate::reader::parked::ParkedRow;
use crate::reader::queue::QueueRow;
use crate::reader::quota::Quota;
use crate::reader::releases::Released;
use crate::reader::runner::Runner;
use crate::reader::sessions::{RunnerSession, Sessions};
use crate::reader::settings::Settings;
use crate::reader::shares::Shares;
use crate::reader::stuck::StuckRow;
use crate::reader::systems::RedSystem;
use crate::reader::testsjob::TestsJob;
use crate::reader::usage::Usage;
use crate::reader::waiting::Waiting;
use crate::reader::watchdog::Watchdog;
use crate::Error;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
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

/// One lane: its key, its heading's key and its name, its runner (or why it could not be read), what it has in flight, its
/// queue, its parked, its later and its done
pub struct Lane {
    pub key: &'static str,
    pub title: &'static str,
    pub name: &'static str,
    pub runner: Result<Runner, Error>,
    pub flight: Result<InFlight, Error>,
    pub queue: Listed<QueueRow>,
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
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Listed {
            rows: vec![],
            bad: vec![format!("{what}: {e}")],
        }),
    }
}

/// What the reader made under `what`, as the result a card shows: its own reason (its `Err`), `not read` before it is made, or why
/// the value does not read as `T`, said `<what>: <why>`
fn made<T: DeserializeOwned>(v: &Value, what: &str) -> Result<T, Error> {
    match v {
        Value::Null => Err(Error::Unread("not read".into())),
        v => serde_json::from_value::<Result<T, String>>(v.clone())
            .unwrap_or_else(|e| Err(format!("{what}: {e}")))
            .map_err(Error::Unread),
    }
}

/// A lane's runner as the reader made it (reader/runner.rs): not made yet is a reason in red, never "not running"
pub fn runner(r: &Value, lane: &str) -> Result<Runner, Error> {
    made(&r["runners"][lane], "runners")
}

/// The tests job as the reader made it (reader/testsjob.rs): not made yet, or a file that does not parse, is a reason in red
pub fn tests_job(r: &Value) -> Result<TestsJob, Error> {
    made(&r["tests_job"], "tests_job")
}

/// The Errors card as the reader made it (reader/errors.rs): not made yet, or a store that does not read, is a reason in red,
/// never calm counts of 0
pub fn errors(r: &Value) -> Result<Errors, Error> {
    made(&r["errors"], "errors")
}

/// The Released card's rows (reader/releases.rs): none before they are made
pub fn released(r: &Value) -> Released {
    typed(r, "releases")
}

/// The systems the check found red (reader/systems.rs): none before they are made
pub fn systems(r: &Value) -> Vec<RedSystem> {
    typed(r, "systems")
}

/// Usage against the gate as the reader made it (reader/usage.rs): not read before it is made
pub fn usage(r: &Value) -> Usage {
    match &r["usage"] {
        Value::Null => Usage::default(),
        v => Usage::deserialize(v).unwrap_or_else(|e| Usage {
            line: Err(format!("usage: {e}")),
            ..Usage::default()
        }), // no copy of the read first
    }
}

/// Each runner's share of the week (reader/shares.rs): not read before it is made, and one that is odd says so
pub fn shares(r: &Value) -> Shares {
    match &r["shares"] {
        Value::Null => Err("not read".into()),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(format!("shares: {e}"))),
    }
}

/// A lane's In flight as the reader made it (reader/flight.rs, tools.rs): not made yet is a reason in red, never "nothing runs"
pub fn flight(r: &Value, lane: &str) -> Result<InFlight, Error> {
    made(&r["flights"][lane], "flights")
}

/// A lane's Queue rows as the reader made them (reader/queue.rs): a lane it did not make is an empty one, an odd one a red line
pub fn queue(r: &Value, lane: &str) -> Listed<QueueRow> {
    listed(r, "queues", lane)
}

/// The rows of what needs the maintainer's answer as the reader made them (reader/waiting.rs); the default before it is made
pub fn waiting(r: &Value) -> Waiting {
    match &r["waiting"] {
        Value::Null => Waiting::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| {
            let why = format!("waiting: {e}");
            Waiting { needs: Err(why) }
        }),
    }
}

/// The background Claude jobs as the reader made them (reader/jobrows.rs); the four defaults before they are made
pub fn jobs(r: &Value) -> Vec<Job> {
    match &r["jobs"] {
        Value::Null => jobrows::defaults(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|_| jobrows::defaults()),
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
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Watchdog {
            running: Err(format!("watchdog: {e}")),
            ..Watchdog::default()
        }),
    }
}

/// Antigravity's quota as the last run of agy gave it (reader/quota.rs): None before the first
pub fn quota(r: &Value) -> Option<Result<Quota, Error>> {
    match &r["quota"] {
        Value::Null => None,
        v => Some(made(v, "quota")),
    }
}

/// A lane of the read: every part of it is read the same way, keyed by the lane
fn lane_of(r: &Value, key: &'static str, title: &'static str, name: &'static str) -> Lane {
    Lane {
        key,
        title,
        name,
        runner: runner(r, key),
        flight: flight(r, key),
        queue: queue(r, key),
        parked: listed(r, "parked", key),
        later: listed(r, "later", key),
        done: done_of(r, key),
    }
}

/// The five lanes in the board's order; every part of a lane is read the same way, keyed by the lane
pub fn lanes(r: &Value) -> Vec<Lane> {
    vec![
        lane_of(r, "queue", "FEATURES", "Features"),
        lane_of(r, "bugs", "BUGS", "Bugs"),
        lane_of(r, "testfix", "TESTS", "Tests"),
        lane_of(r, "tools", "TOOLS", "Tools"),
        lane_of(r, "refactor", "REFACTOR", "Refactor"),
    ]
}

/// The builders 2..n of the lane `key` (its title and name given), by number: not lanes of their own, each In flight is a part of the lane's card
pub fn builders(r: &Value, key: &str, title: &str, name: &str) -> Vec<Lane> {
    let mut found: Vec<(u32, &str)> = r["runners"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, _)| {
            LaneBuilder::of_key(k)
                .filter(|b| b.row.1 == key)
                .map(|b| (b.n, k.as_str()))
        })
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|(n, k)| {
            lane_of(
                r,
                LaneBuilder::kept(k.to_string()),
                LaneBuilder::kept(format!("{title} {n}")),
                LaneBuilder::kept(format!("{name} {n}")),
            )
        })
        .collect()
}

/// What is stuck (reader/stuck.rs): none before it is made, and rows that are odd say so
pub fn stuck(r: &Value) -> Result<Vec<StuckRow>, Error> {
    match &r["stuck"] {
        Value::Null => Ok(vec![]),
        v => serde_json::from_value(v.clone()).map_err(|e| Error::Unread(format!("stuck: {e}"))),
    }
}

/// The build lock (reader/originlock.rs): none held before it is made, and one that is odd or could not be read is a reason
pub fn build_lock(r: &Value) -> Result<BuildLock, Error> {
    match &r["build_lock"] {
        Value::Null => Ok(BuildLock::NoneHeld),
        v => made(v, "build_lock"),
    }
}

/// What the reader could not read, one line each: the reason
pub fn unread(r: &Value) -> Vec<String> {
    list(&r["unread"])
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect()
}

/// The usage gate's pause of a lane's runner, when it has one; an empty one (asleep in the wait, the gate's file gone) is none
fn gate(lane: &Lane) -> Option<GatePause> {
    lane.runner
        .as_ref()
        .ok()?
        .paused
        .clone()
        .filter(|p| *p != GatePause::default())
}

/// What a lane the usage gate pauses says: "Waits for room · 07:26"; none while the gate does not hold it
pub fn gate_wait(lane: &Lane) -> Option<String> {
    gate(lane).map(|p| GateWords::hold(&p).0)
}

/// When the builds go on, while a lane waits for the gate: the first lane's time ("" when none waits)
pub fn next_build(r: &Value) -> String {
    let all: Vec<GatePause> = lanes(r).iter().filter_map(gate).collect();
    let at = |time: fn(&GatePause) -> &String| all.iter().map(time).find(|t| !t.is_empty());
    at(|p| &p.until)
        .or_else(|| at(|p| &p.next_look))
        .cloned()
        .unwrap_or_default()
}

/// The Sessions card as the reader made it (reader/sessions.rs): not made yet is an empty one, an odd one a red line
pub fn sessions(r: &Value) -> Sessions {
    match &r["sessions"] {
        Value::Null => Sessions::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Sessions {
            bad: vec![format!("Sessions: {e}")],
            ..Sessions::default()
        }),
    }
}

/// The Log card's lines (reader/log.rs): an error when they were not made
pub fn log(r: &Value) -> Result<Vec<String>, Error> {
    made(&r["log"], "log")
}

/// A runner's session, when one runs: the one whose lane is the runner's (the features runner's has none, and is no job)
pub fn runner_session(r: &Value, lane: &str) -> Option<RunnerSession> {
    let own = if lane == "queue" { "" } else { lane };
    sessions(r).runner.into_iter().find(|s| {
        s.lane == own
            && !crate::reader::settings::JOBS
                .iter()
                .any(|(k, _, _)| *k == s.label)
    })
}

/// A job's session, when one runs: the one whose label is the job's key
pub fn job_session(r: &Value, key: &str) -> Option<RunnerSession> {
    sessions(r).runner.into_iter().find(|s| s.label == key)
}

/// A lane's folder in dev/queue (the features lane's is app, the tests lane's tests)
pub fn folder(lane: &str) -> &str {
    match lane {
        "queue" => "app",
        "testfix" => "tests",
        other => other,
    }
}
