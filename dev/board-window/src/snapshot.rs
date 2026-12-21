use crate::control::worker::LaneWorker;
use crate::gatewords::GateWords;
use crate::loops::digs::Dig;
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
use crate::reader::quota::{Quota, QuotaReading};
use crate::reader::releases::{NextRelease, Released};
use crate::reader::runner::Runner;
use crate::reader::series::AgySplit;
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
use crate::topics::Topic;
use crate::watchdog::alerts::AlertNotice;
use crate::watchdog::healthlook::Found;
use crate::Error;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

const LANE_DEFS: [(&str, &str, &str); 5] = [
    ("queue", "FEATURES", APP_FEATURES),
    ("bugs", "BUGS", APP_BUGS),
    ("testfix", "TESTS", "Tests"),
    ("tools", "TOOLS", "Tools"),
    ("refactor", "REFACTOR", "Refactor"),
];

fn clone_res<T: Clone>(r: &Result<T, Error>) -> Result<T, Error> {
    match r {
        Ok(v) => Ok(v.clone()),
        Err(e) => Err(e.again()),
    }
}

fn same_res<T: PartialEq>(a: &Result<T, Error>, b: &Result<T, Error>) -> bool {
    match (a, b) {
        (Ok(x), Ok(y)) => x == y,
        (Err(x), Err(y)) => x.to_string() == y.to_string(),
        _ => false,
    }
}

fn same_arc<T: PartialEq>(a: &Arc<T>, b: &Arc<T>) -> bool {
    Arc::ptr_eq(a, b) || **a == **b
}

#[derive(Debug)]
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

impl Clone for Lane {
    fn clone(&self) -> Self {
        Self {
            key: self.key,
            title: self.title,
            name: self.name,
            runner: clone_res(&self.runner),
            flight: clone_res(&self.flight),
            queue: self.queue.clone(),
            parked: self.parked.clone(),
            later: self.later.clone(),
            done: self.done.clone(),
            stuck: self.stuck.clone(),
            wait: self.wait.clone(),
        }
    }
}

impl Lane {
    pub fn same(&self, other: &Self) -> bool {
        self.key == other.key
            && self.title == other.title
            && self.name == other.name
            && same_res(&self.runner, &other.runner)
            && same_res(&self.flight, &other.flight)
            && self.queue == other.queue
            && self.parked == other.parked
            && self.later == other.later
            && self.done == other.done
            && self.stuck == other.stuck
            && self.wait == other.wait
    }
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub loaded: bool,
    pub now: String,
    pub holds: Arc<Holds>,
    pub settings: Arc<Settings>,
    pub watchdog: Arc<Watchdog>,
    pub health: Arc<Result<Option<Vec<Found>>, Error>>,
    pub github_alerts: Arc<Vec<AlertNotice>>,
    pub sessions: Arc<Sessions>,
    pub log: Arc<Result<Vec<String>, Error>>,
    pub usage: Arc<Usage>,
    pub pace: Arc<Option<Usage>>,
    pub has_pace: bool,
    pub quota: Arc<Option<Quota>>,
    pub quota_history: Arc<Vec<QuotaReading>>,
    pub agy_series: Arc<Option<AgySplit>>,
    pub shares: Arc<Shares>,
    pub lanes: Arc<Vec<Lane>>,
    pub workers: Arc<BTreeMap<String, Vec<Lane>>>,
    pub done_marks: Arc<BTreeMap<String, Option<String>>>,
    pub tests_job: Arc<Result<TestsJob, Error>>,
    pub errors: Arc<Result<Errors, Error>>,
    pub releases: Arc<Released>,
    pub next_release: Arc<NextRelease>,
    pub systems: Arc<Vec<RedSystem>>,
    pub item_costs: Arc<Vec<SizeRow>>,
    pub item_history: Arc<BTreeMap<Step, History>>,
    pub waiting: Arc<Waiting>,
    pub jobs: Arc<Vec<Job>>,
    pub stuck: Arc<Result<Vec<StuckRow>, Error>>,
    pub build_lock: Arc<Result<BuildLock, Error>>,
    pub unread: Arc<Vec<String>>,
    pub topics: Arc<Option<Vec<Topic>>>,
    pub digs: Arc<Option<Vec<Dig>>>,
    pub settle_flag: Option<SystemTime>,
    pub load_limit: Option<f32>,
    pub away: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self::empty()
    }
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

fn typed<T: DeserializeOwned + Default>(r: &Value, key: &str) -> T {
    match &r[key] {
        Value::Null => T::default(),
        v => T::deserialize(v).unwrap_or_default(),
    }
}

fn lane_of(
    r: &Value,
    key: &'static str,
    title: &'static str,
    name: &'static str,
    holds: &Holds,
    stuck: &[StuckRow],
) -> Lane {
    Lane {
        key,
        title,
        name,
        runner: made(&r["runners"][key], "runners"),
        flight: made(&r["flights"][key], "flights"),
        queue: listed(r, "queues", key),
        parked: listed(r, "parked", key),
        later: listed(r, "later", key),
        done: done_of(r, key),
        stuck: crate::reader::stuck::of_lane(stuck, key).cloned(),
        wait: holds.wait_of(key).map(String::from),
    }
}

fn workers_of(
    r: &Value,
    key: &str,
    title: &str,
    name: &str,
    holds: &Holds,
    stuck: &[StuckRow],
) -> Vec<Lane> {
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
                holds,
                stuck,
            )
        })
        .collect()
}

fn health_of(r: &Value) -> Result<Option<Vec<Found>>, Error> {
    match &r["health"] {
        Value::Null => Ok(None),
        v => made(v, "health").map(Some),
    }
}

fn stuck_of(r: &Value) -> Result<Vec<StuckRow>, Error> {
    match &r["stuck"] {
        Value::Null => Ok(vec![]),
        v => serde_json::from_value(v.clone()).map_err(|e| Error::Unread(format!("stuck: {e}"))),
    }
}

fn build_lock_of(r: &Value) -> Result<BuildLock, Error> {
    match &r["build_lock"] {
        Value::Null => Ok(BuildLock::NoneHeld),
        v => made(v, "build_lock"),
    }
}

fn item_history_of(r: &Value) -> BTreeMap<Step, History> {
    let raw: BTreeMap<String, History> = typed(r, "item_history");
    raw.into_iter()
        .filter_map(|(name, h)| Step::from_short_name(&name).map(|step| (step, h)))
        .collect()
}

fn quota_of(r: &Value) -> Option<Quota> {
    match &r["quota"] {
        Value::Null => None,
        v => serde_json::from_value(v.clone()).ok(),
    }
}

fn shares_of(r: &Value) -> Shares {
    match &r["shares"] {
        Value::Null => Err("not read".into()),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Err(format!("shares: {e}"))),
    }
}

fn jobs_of(r: &Value) -> Vec<Job> {
    match &r["jobs"] {
        Value::Null => jobrows::defaults(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|_| jobrows::defaults()),
    }
}

fn watchdog_of(r: &Value) -> Watchdog {
    match &r["watchdog"] {
        Value::Null => Watchdog::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Watchdog {
            running: Err(format!("watchdog: {e}")),
            ..Watchdog::default()
        }),
    }
}

fn sessions_of(r: &Value) -> Sessions {
    match &r["sessions"] {
        Value::Null => Sessions::default(),
        v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Sessions {
            bad: vec![format!("Sessions: {e}")],
            ..Sessions::default()
        }),
    }
}

fn done_marks_of(r: &Value) -> BTreeMap<String, Option<String>> {
    r["doneMarks"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| (k.clone(), v.as_str().map(String::from)))
        .collect()
}

fn unread_of(r: &Value) -> Vec<String> {
    Snapshot::list(&r["unread"])
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect()
}

fn gate_of(lane: &Lane) -> Option<GatePause> {
    lane.runner.as_ref().ok()?.paused.clone()
}

impl Snapshot {
    pub fn empty() -> Self {
        let lanes: Vec<Lane> = LANE_DEFS
            .iter()
            .map(|&(key, title, name)| Lane {
                key,
                title,
                name,
                runner: Err(Error::Unread("not read".into())),
                flight: Err(Error::Unread("not read".into())),
                queue: Listed::default(),
                parked: Listed::default(),
                later: Listed::default(),
                done: Err("not read".into()),
                stuck: None,
                wait: None,
            })
            .collect();
        Self {
            loaded: false,
            now: String::new(),
            holds: Arc::new(Holds::default()),
            settings: Arc::new(Settings::default()),
            watchdog: Arc::new(Watchdog::default()),
            health: Arc::new(Ok(None)),
            github_alerts: Arc::new(vec![]),
            sessions: Arc::new(Sessions::default()),
            log: Arc::new(Err(Error::Unread("not read".into()))),
            usage: Arc::new(Usage::default()),
            pace: Arc::new(None),
            has_pace: false,
            quota: Arc::new(None),
            quota_history: Arc::new(vec![]),
            agy_series: Arc::new(None),
            shares: Arc::new(Err("not read".into())),
            lanes: Arc::new(lanes),
            workers: Arc::new(BTreeMap::new()),
            done_marks: Arc::new(BTreeMap::new()),
            tests_job: Arc::new(Err(Error::Unread("not read".into()))),
            errors: Arc::new(Err(Error::Unread("not read".into()))),
            releases: Arc::new(Released::default()),
            next_release: Arc::new(NextRelease::default()),
            systems: Arc::new(vec![]),
            item_costs: Arc::new(vec![]),
            item_history: Arc::new(BTreeMap::new()),
            waiting: Arc::new(Waiting::default()),
            jobs: Arc::new(jobrows::defaults()),
            stuck: Arc::new(Ok(vec![])),
            build_lock: Arc::new(Ok(BuildLock::NoneHeld)),
            unread: Arc::new(vec![]),
            topics: Arc::new(None),
            digs: Arc::new(None),
            settle_flag: None,
            load_limit: None,
            away: false,
        }
    }

    pub fn of(r: &Value) -> Self {
        if r.is_null() {
            return Self::empty();
        }
        let topics: Option<Vec<Topic>> = match &r["topics"] {
            Value::Null => None,
            v => serde_json::from_value(v.clone()).ok(),
        };
        let digs: Option<Vec<Dig>> = match &r["digs"] {
            Value::Null => None,
            v => serde_json::from_value(v.clone()).ok(),
        };
        Self::build(r, topics, digs, None)
    }

    pub fn of_owned(mut r: Value) -> Self {
        if r.is_null() {
            return Self::empty();
        }
        let topics: Option<Vec<Topic>> = match r.get_mut("topics").map(Value::take) {
            None | Some(Value::Null) => None,
            Some(v) => serde_json::from_value(v).ok(),
        };
        let digs: Option<Vec<Dig>> = match r.get_mut("digs").map(Value::take) {
            None | Some(Value::Null) => None,
            Some(v) => serde_json::from_value(v).ok(),
        };
        Self::build(&r, topics, digs, None)
    }

    pub fn from_read(
        r: &Value,
        topics: Vec<Topic>,
        digs: Vec<Dig>,
        settle_flag: Option<SystemTime>,
    ) -> Self {
        Self::build(r, Some(topics), Some(digs), settle_flag)
    }

    fn build(
        r: &Value,
        topics: Option<Vec<Topic>>,
        digs: Option<Vec<Dig>>,
        settle_flag: Option<SystemTime>,
    ) -> Self {
        let holds = Self::holds_of(r);
        let stuck = stuck_of(r);
        let stuck_rows = stuck.as_deref().unwrap_or(&[]);
        let lanes: Vec<Lane> = LANE_DEFS
            .iter()
            .map(|&(key, title, name)| lane_of(r, key, title, name, &holds, stuck_rows))
            .collect();
        let workers: BTreeMap<String, Vec<Lane>> = LANE_DEFS
            .iter()
            .map(|&(key, title, name)| {
                (
                    key.to_string(),
                    workers_of(r, key, title, name, &holds, stuck_rows),
                )
            })
            .collect();
        let has_pace = r.get("pace").is_some();
        let pace = Self::pace_opt(r);
        let agy_series = Self::agy_series_of(r);
        Self {
            loaded: true,
            now: Self::text(r, "now").to_string(),
            holds: Arc::new(holds),
            settings: Arc::new(Self::settings_of(r)),
            watchdog: Arc::new(watchdog_of(r)),
            health: Arc::new(health_of(r)),
            github_alerts: Arc::new(typed(r, "github_alerts")),
            sessions: Arc::new(sessions_of(r)),
            log: Arc::new(made(&r["log"], "log")),
            usage: Arc::new(Self::usage_of(r)),
            pace: Arc::new(pace),
            has_pace,
            quota: Arc::new(quota_of(r)),
            quota_history: Arc::new(Vec::deserialize(&r["quota_history"]).unwrap_or_default()),
            agy_series: Arc::new(agy_series),
            shares: Arc::new(shares_of(r)),
            lanes: Arc::new(lanes),
            workers: Arc::new(workers),
            done_marks: Arc::new(done_marks_of(r)),
            tests_job: Arc::new(made(&r["tests_job"], "tests_job")),
            errors: Arc::new(made(&r["errors"], "errors")),
            releases: Arc::new(typed(r, "releases")),
            next_release: Arc::new(typed(r, "next_release")),
            systems: Arc::new(typed(r, "systems")),
            item_costs: Arc::new(Vec::deserialize(&r["item_costs"]).unwrap_or_default()),
            item_history: Arc::new(item_history_of(r)),
            waiting: Arc::new(Self::waiting_of(r)),
            jobs: Arc::new(jobs_of(r)),
            stuck: Arc::new(stuck),
            build_lock: Arc::new(build_lock_of(r)),
            unread: Arc::new(unread_of(r)),
            topics: Arc::new(topics),
            digs: Arc::new(digs),
            settle_flag,
            load_limit: None,
            away: r["away"].as_bool().unwrap_or(false),
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.loaded
    }

    pub fn pace_usage(&self) -> &Usage {
        self.pace.as_ref().as_ref().unwrap_or(&self.usage)
    }

    pub fn lane(&self, key: &str) -> Option<&Lane> {
        self.lanes
            .iter()
            .find(|l| l.key == key)
            .or_else(|| self.workers.values().flatten().find(|l| l.key == key))
    }

    pub fn workers(&self, key: &str) -> &[Lane] {
        self.workers.get(key).map_or(&[], Vec::as_slice)
    }

    pub fn runner_session(&self, lane: &str) -> Option<&RunnerSession> {
        let own = if lane == "queue" { "" } else { lane };
        self.sessions.runner.iter().find(|s| {
            s.lane == own
                && !crate::reader::settings::JOBS
                    .iter()
                    .any(|(k, _, _)| *k == s.label)
        })
    }

    pub fn job_session(&self, key: &str) -> Option<&RunnerSession> {
        self.sessions.runner.iter().find(|s| s.label == key)
    }

    pub fn next_build(&self) -> String {
        let all: Vec<GatePause> = self.lanes.iter().filter_map(gate_of).collect();
        let at = |time: fn(&GatePause) -> &String| all.iter().map(time).find(|t| !t.is_empty());
        at(|p| &p.until)
            .or_else(|| at(|p| &p.next_look))
            .cloned()
            .unwrap_or_default()
    }

    pub fn done_mark(&self, key: &str) -> Option<&str> {
        self.done_marks.get(key).and_then(|o| o.as_deref())
    }

    pub fn same(&self, other: &Self) -> bool {
        self.loaded == other.loaded
            && self.now == other.now
            && self.has_pace == other.has_pace
            && self.settle_flag == other.settle_flag
            && self.load_limit.map(f32::to_bits) == other.load_limit.map(f32::to_bits)
            && self.away == other.away
            && same_arc(&self.holds, &other.holds)
            && same_arc(&self.settings, &other.settings)
            && same_arc(&self.watchdog, &other.watchdog)
            && (Arc::ptr_eq(&self.health, &other.health) || same_res(&self.health, &other.health))
            && same_arc(&self.github_alerts, &other.github_alerts)
            && same_arc(&self.sessions, &other.sessions)
            && (Arc::ptr_eq(&self.log, &other.log) || same_res(&self.log, &other.log))
            && same_arc(&self.usage, &other.usage)
            && same_arc(&self.pace, &other.pace)
            && same_arc(&self.quota, &other.quota)
            && same_arc(&self.quota_history, &other.quota_history)
            && same_arc(&self.agy_series, &other.agy_series)
            && same_arc(&self.shares, &other.shares)
            && (Arc::ptr_eq(&self.lanes, &other.lanes)
                || (self.lanes.len() == other.lanes.len()
                    && self
                        .lanes
                        .iter()
                        .zip(other.lanes.iter())
                        .all(|(a, b)| a.same(b))))
            && (Arc::ptr_eq(&self.workers, &other.workers)
                || (self.workers.len() == other.workers.len()
                    && self.workers.iter().zip(other.workers.iter()).all(
                        |((ka, va), (kb, vb))| {
                            ka == kb
                                && va.len() == vb.len()
                                && va.iter().zip(vb.iter()).all(|(x, y)| x.same(y))
                        },
                    )))
            && same_arc(&self.done_marks, &other.done_marks)
            && (Arc::ptr_eq(&self.tests_job, &other.tests_job)
                || same_res(&self.tests_job, &other.tests_job))
            && (Arc::ptr_eq(&self.errors, &other.errors) || same_res(&self.errors, &other.errors))
            && same_arc(&self.releases, &other.releases)
            && same_arc(&self.next_release, &other.next_release)
            && same_arc(&self.systems, &other.systems)
            && same_arc(&self.item_costs, &other.item_costs)
            && same_arc(&self.item_history, &other.item_history)
            && same_arc(&self.waiting, &other.waiting)
            && same_arc(&self.jobs, &other.jobs)
            && (Arc::ptr_eq(&self.stuck, &other.stuck) || same_res(&self.stuck, &other.stuck))
            && (Arc::ptr_eq(&self.build_lock, &other.build_lock)
                || same_res(&self.build_lock, &other.build_lock))
            && same_arc(&self.unread, &other.unread)
            && same_arc(&self.topics, &other.topics)
            && same_arc(&self.digs, &other.digs)
    }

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
        Self::list(v)
            .iter()
            .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
            .collect()
    }

    pub fn point(v: &Value) -> Option<[f64; 2]> {
        Some([v[0].as_f64()?, v[1].as_f64()?])
    }

    pub fn gate_wait(lane: &Lane) -> Option<String> {
        gate_of(lane).map(|p| GateWords::hold(&p).0)
    }

    pub fn folder(lane: &str) -> &str {
        match lane {
            "queue" => "app",
            "testfix" => "tests",
            other => other,
        }
    }

    pub fn holds_of(r: &Value) -> Holds {
        typed(r, "holds")
    }

    pub fn settings_of(r: &Value) -> Settings {
        typed(r, "settings")
    }

    pub fn usage_of(r: &Value) -> Usage {
        match &r["usage"] {
            Value::Null => Usage::default(),
            v => Usage::deserialize(v).unwrap_or_else(|e| Usage {
                line: Err(format!("usage: {e}")),
                ..Usage::default()
            }),
        }
    }

    pub fn waiting_of(r: &Value) -> Waiting {
        match &r["waiting"] {
            Value::Null => Waiting::default(),
            v => serde_json::from_value(v.clone()).unwrap_or_else(|e| {
                let why = format!("waiting: {e}");
                Waiting { needs: Err(why) }
            }),
        }
    }

    pub fn queue_of(r: &Value, lane: &str) -> Listed<QueueRow> {
        listed(r, "queues", lane)
    }

    pub fn runner_of(r: &Value, lane: &str) -> Result<Runner, Error> {
        made(&r["runners"][lane], "runners")
    }

    pub fn lanes_of(r: &Value) -> Vec<Lane> {
        let holds = Self::holds_of(r);
        let stuck = stuck_of(r).unwrap_or_default();
        LANE_DEFS
            .iter()
            .map(|&(key, title, name)| lane_of(r, key, title, name, &holds, &stuck))
            .collect()
    }

    pub fn pace_opt(r: &Value) -> Option<Usage> {
        match &r["pace"] {
            Value::Null => None,
            v => Some(serde_json::from_value(v.clone()).unwrap_or_else(|e| Usage {
                line: Err(format!("pace: {e}")),
                ..Usage::default()
            })),
        }
    }

    pub fn pace_of(r: &Value) -> Usage {
        Self::pace_opt(r).unwrap_or_else(|| Self::usage_of(r))
    }

    pub fn agy_series_of(r: &Value) -> Option<AgySplit> {
        serde_json::from_value(r["agy_series"].clone()).ok()
    }

    pub fn errors_of(r: &Value) -> Result<Errors, Error> {
        made(&r["errors"], "errors")
    }
}
