use crate::control::worker::LaneWorker;
use crate::gatewords::GateWords;
use crate::reader::done::LaneDone;
use crate::reader::errors::Errors;
use crate::reader::flight::InFlight;
use crate::reader::gateheld::GatePause;
use crate::reader::holds::Holds;
use crate::reader::itemcosts::{History, SizeRow};
use crate::reader::items::Listed;
use crate::reader::jobrows::{self, Job};
use crate::reader::later::LaterRow;
use crate::reader::originlock::BuildLock;
use crate::reader::parked::ParkedRow;
use crate::reader::queue::QueueRow;
use crate::reader::releases::{NextRelease, Released};
use crate::reader::runner::Runner;
use crate::reader::sessions::{RunnerSession, Sessions};
use crate::reader::settings::Settings;
use crate::reader::shares::Shares;
use crate::reader::sources::Step;
use crate::reader::stuck::StuckRow;
use crate::reader::systems::RedSystem;
use crate::reader::testsjob::TestsJob;
use crate::reader::usage::Usage;
use crate::reader::waiting::Waiting;
use crate::reader::watchdog::Watchdog;
use crate::runners::{APP_BUGS, APP_FEATURES};
use crate::watchdog::alerts::AlertNotice;
use crate::watchdog::healthlook::Found;
use crate::Error;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

pub fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.0)
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub fn points(v: &Value) -> Vec<[f64; 2]> {
    list(v)
        .iter()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .collect()
}

pub fn point(v: &Value) -> Option<[f64; 2]> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}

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
    pub stuck: Option<StuckRow>,
    pub wait: Option<String>,
}

fn done_of(r: &Value, key: &str) -> LaneDone {
    match &r["done"][key] {
        Value::Null => Err("not read".into()),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(e.to_string())),
    }
}

fn listed<T: DeserializeOwned>(r: &Value, what: &str, key: &str) -> Listed<T> {
    match &r[what][key] {
        Value::Null => Listed::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Listed {
            rows: vec![],
            bad: vec![format!("{what}: {e}")],
        }),
    }
}

fn made<T: DeserializeOwned>(v: &Value, what: &str) -> Result<T, Error> {
    match v {
        Value::Null => Err(Error::Unread("not read".into())),
        v => serde_json::from_value::<Result<T, String>>(v.clone())
            .unwrap_or_else(|e| Err(format!("{what}: {e}")))
            .map_err(Error::Unread),
    }
}

pub fn runner(r: &Value, lane: &str) -> Result<Runner, Error> {
    made(&r["runners"][lane], "runners")
}

pub fn tests_job(r: &Value) -> Result<TestsJob, Error> {
    made(&r["tests_job"], "tests_job")
}

pub fn errors(r: &Value) -> Result<Errors, Error> {
    made(&r["errors"], "errors")
}

pub fn health(r: &Value) -> Result<Option<Vec<Found>>, Error> {
    match &r["health"] {
        Value::Null => Ok(None),
        v => made(v, "health").map(Some),
    }
}

pub fn released(r: &Value) -> Released {
    typed(r, "releases")
}

pub fn next_release(r: &Value) -> NextRelease {
    typed(r, "next_release")
}

pub fn systems(r: &Value) -> Vec<RedSystem> {
    typed(r, "systems")
}

pub fn github_alerts(r: &Value) -> Vec<AlertNotice> {
    typed(r, "github_alerts")
}

pub fn item_costs(r: &Value) -> Vec<SizeRow> {
    Vec::deserialize(&r["item_costs"]).unwrap_or_default()
}

pub fn item_history(r: &Value) -> BTreeMap<Step, History> {
    let raw: BTreeMap<String, History> = typed(r, "item_history");
    raw.into_iter()
        .filter_map(|(name, h)| Step::from_short_name(&name).map(|step| (step, h)))
        .collect()
}

pub fn usage(r: &Value) -> Usage {
    match &r["usage"] {
        Value::Null => Usage::default(),
        v => Usage::deserialize(v).unwrap_or_else(|e| Usage {
            line: Err(format!("usage: {e}")),
            ..Usage::default()
        }),
    }
}

pub fn quota(r: &Value) -> Option<crate::reader::quota::Quota> {
    match &r["quota"] {
        Value::Null => None,
        v => serde_json::from_value(v.clone()).ok(),
    }
}

pub fn quota_history(r: &Value) -> Vec<crate::reader::quota::QuotaReading> {
    Vec::deserialize(&r["quota_history"]).unwrap_or_default()
}

pub fn shares(r: &Value) -> Shares {
    match &r["shares"] {
        Value::Null => Err("not read".into()),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(format!("shares: {e}"))),
    }
}

pub fn flight(r: &Value, lane: &str) -> Result<InFlight, Error> {
    made(&r["flights"][lane], "flights")
}

pub fn queue(r: &Value, lane: &str) -> Listed<QueueRow> {
    listed(r, "queues", lane)
}

pub fn waiting(r: &Value) -> Waiting {
    match &r["waiting"] {
        Value::Null => Waiting::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| {
            let why = format!("waiting: {e}");
            Waiting { needs: Err(why) }
        }),
    }
}

pub fn jobs(r: &Value) -> Vec<Job> {
    match &r["jobs"] {
        Value::Null => jobrows::defaults(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|_| jobrows::defaults()),
    }
}

fn typed<T: DeserializeOwned + Default>(r: &Value, key: &str) -> T {
    match &r[key] {
        Value::Null => T::default(),
        v => T::deserialize(v).unwrap_or_default(),
    }
}

pub fn holds(r: &Value) -> Holds {
    typed(r, "holds")
}

pub fn settings(r: &Value) -> Settings {
    typed(r, "settings")
}

pub fn watchdog(r: &Value) -> Watchdog {
    match &r["watchdog"] {
        Value::Null => Watchdog::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Watchdog {
            running: Err(format!("watchdog: {e}")),
            ..Watchdog::default()
        }),
    }
}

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
        stuck: crate::reader::stuck::of_lane(&stuck(r).unwrap_or_default(), key).cloned(),
        wait: holds(r).wait_of(key).map(String::from),
    }
}

pub fn lanes(r: &Value) -> Vec<Lane> {
    vec![
        lane_of(r, "queue", "FEATURES", APP_FEATURES),
        lane_of(r, "bugs", "BUGS", APP_BUGS),
        lane_of(r, "testfix", "TESTS", "Tests"),
        lane_of(r, "tools", "TOOLS", "Tools"),
        lane_of(r, "refactor", "REFACTOR", "Refactor"),
    ]
}

pub fn workers(r: &Value, key: &str, title: &str, name: &str) -> Vec<Lane> {
    let mut found: Vec<(u32, &str)> = r["runners"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, _)| {
            LaneWorker::of_key(k)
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
                LaneWorker::kept(k.to_string()),
                LaneWorker::kept(format!("{title} {n}")),
                LaneWorker::kept(format!("{name} {n}")),
            )
        })
        .collect()
}

pub fn stuck(r: &Value) -> Result<Vec<StuckRow>, Error> {
    match &r["stuck"] {
        Value::Null => Ok(vec![]),
        v => serde_json::from_value(v.clone()).map_err(|e| Error::Unread(format!("stuck: {e}"))),
    }
}

pub fn build_lock(r: &Value) -> Result<BuildLock, Error> {
    match &r["build_lock"] {
        Value::Null => Ok(BuildLock::NoneHeld),
        v => made(v, "build_lock"),
    }
}

pub fn unread(r: &Value) -> Vec<String> {
    list(&r["unread"])
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect()
}

fn gate(lane: &Lane) -> Option<GatePause> {
    lane.runner.as_ref().ok()?.paused.clone()
}

pub fn gate_wait(lane: &Lane) -> Option<String> {
    gate(lane).map(|p| GateWords::hold(&p).0)
}

pub fn next_build(r: &Value) -> String {
    let all: Vec<GatePause> = lanes(r).iter().filter_map(gate).collect();
    let at = |time: fn(&GatePause) -> &String| all.iter().map(time).find(|t| !t.is_empty());
    at(|p| &p.until)
        .or_else(|| at(|p| &p.next_look))
        .cloned()
        .unwrap_or_default()
}

pub fn sessions(r: &Value) -> Sessions {
    match &r["sessions"] {
        Value::Null => Sessions::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Sessions {
            bad: vec![format!("Sessions: {e}")],
            ..Sessions::default()
        }),
    }
}

pub fn log(r: &Value) -> Result<Vec<String>, Error> {
    made(&r["log"], "log")
}

pub fn runner_session(r: &Value, lane: &str) -> Option<RunnerSession> {
    let own = if lane == "queue" { "" } else { lane };
    sessions(r).runner.into_iter().find(|s| {
        s.lane == own
            && !crate::reader::settings::JOBS
                .iter()
                .any(|(k, _, _)| *k == s.label)
    })
}

pub fn job_session(r: &Value, key: &str) -> Option<RunnerSession> {
    sessions(r).runner.into_iter().find(|s| s.label == key)
}

pub fn folder(lane: &str) -> &str {
    match lane {
        "queue" => "app",
        "testfix" => "tests",
        other => other,
    }
}
