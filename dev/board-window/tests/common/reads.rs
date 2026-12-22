use prw_dev::reader::errors::Errors;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::holds::{By as PausedBy, Holds, How, Pause, Stop};
use prw_dev::reader::items::Listed;
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::releases::Released;
use prw_dev::reader::runner::Runner;
use prw_dev::reader::settings::Settings;
use prw_dev::reader::testsjob::TestsJob;
use prw_dev::reader::usage::Usage;
use serde_json::Value;

pub const LONG_WHY: &str = "Cloud builds are handling these items tonight, so I'll pause the queue and resume once the dev chat confirms they are done";
pub const LONG_WHY_CUT: &str = "Cloud builds are…";

pub fn holds_of(r: &Value) -> Holds {
    serde_json::from_value(r["holds"].clone()).unwrap_or_default()
}

pub fn hold(r: &mut Value, change: impl FnOnce(&mut Holds)) {
    let mut held = holds_of(r);
    change(&mut held);
    r["holds"] = serde_json::json!(held);
}

pub fn set(r: &mut Value, change: impl FnOnce(&mut Settings)) {
    let mut now: Settings = serde_json::from_value(r["settings"].clone()).unwrap_or_default();
    change(&mut now);
    r["settings"] = serde_json::json!(now);
}

pub fn set_top_pause(r: &mut Value, since: &str) {
    hold(r, |h| {
        h.pause = Some(Pause {
            by: PausedBy::You,
            since: Ok(since.into()),
            waiting_for: vec![],
            why: String::new(),
        });
    });
}

pub fn set_lane_pauses(r: &mut Value, held: &[(&str, &str)]) {
    hold(r, |h| {
        h.lanes = held
            .iter()
            .map(|(lane, since)| (lane.to_string(), Ok(since.to_string())))
            .collect();
    });
}

pub fn set_stop(r: &mut Value, how: How) {
    hold(r, |h| {
        h.stop = Some(Stop {
            how,
            since: "09:00".into(),
            waits: String::new(),
            ended: String::new(),
        });
    });
}

pub fn runner_of(r: &Value, lane: &str) -> Result<Runner, String> {
    serde_json::from_value(r["runners"][lane].clone()).unwrap_or_else(|e| Err(e.to_string()))
}

pub fn runner(r: &mut Value, lane: &str, change: impl FnOnce(&mut Runner)) {
    let mut now = runner_of(r, lane).expect("a runner that was read");
    change(&mut now);
    r["runners"][lane] = serde_json::json!(Ok::<_, String>(now));
}

pub fn queue_of(r: &Value, lane: &str) -> Listed<QueueRow> {
    serde_json::from_value(r["queues"][lane].clone()).unwrap_or_default()
}

pub fn queue(r: &mut Value, lane: &str, change: impl FnOnce(&mut Listed<QueueRow>)) {
    let mut now = queue_of(r, lane);
    change(&mut now);
    r["queues"][lane] = serde_json::json!(now);
}

pub fn set_here(r: &mut Value, lane: &str, title: &str) {
    hold(r, |h| {
        h.here.insert(lane.into(), title.into());
    });
}

pub fn flight_of(r: &Value, lane: &str) -> Result<InFlight, String> {
    serde_json::from_value(r["flights"][lane].clone()).unwrap_or_else(|e| Err(e.to_string()))
}

pub fn flight(r: &mut Value, lane: &str, change: impl FnOnce(&mut InFlight)) {
    let mut now = flight_of(r, lane).expect("an In flight that was read");
    change(&mut now);
    r["flights"][lane] = serde_json::json!(Ok::<_, String>(now));
}

pub fn item(r: &mut Value, lane: &str, change: impl FnOnce(&mut Flight)) {
    flight(r, lane, |f| match f {
        InFlight::Item(item) => change(item),
        other => panic!("{lane} has no item in flight: {other:?}"),
    });
}

pub fn tests_job_of(r: &Value) -> Result<TestsJob, String> {
    serde_json::from_value(r["tests_job"].clone()).unwrap_or_else(|e| Err(e.to_string()))
}

pub fn tests_job(r: &mut Value, change: impl FnOnce(&mut TestsJob)) {
    let mut now = tests_job_of(r).expect("a tests job that was read");
    change(&mut now);
    r["tests_job"] = serde_json::json!(Ok::<_, String>(now));
}

pub fn errors_of(r: &Value) -> Result<Errors, String> {
    serde_json::from_value(r["errors"].clone()).unwrap_or_else(|e| Err(e.to_string()))
}

pub fn errors(r: &mut Value, change: impl FnOnce(&mut Errors)) {
    let mut now = errors_of(r).expect("errors that were read");
    change(&mut now);
    r["errors"] = serde_json::json!(Ok::<_, String>(now));
}

pub fn released_of(r: &Value) -> Released {
    serde_json::from_value(r["releases"].clone()).unwrap_or_default()
}

pub fn released(r: &mut Value, change: impl FnOnce(&mut Released)) {
    let mut now = released_of(r);
    change(&mut now);
    r["releases"] = serde_json::json!(now);
}

pub fn usage_of(r: &Value) -> Usage {
    serde_json::from_value(r["usage"].clone()).unwrap_or_default()
}

pub fn usage(r: &mut Value, change: impl FnOnce(&mut Usage)) {
    let mut now = usage_of(r);
    change(&mut now);
    r["usage"] = serde_json::json!(now);
}

pub fn line(r: &mut Value, change: impl FnOnce(&mut prw_dev::cmds::usage::figures::Figures)) {
    usage(r, |u| {
        change(u.line.as_mut().expect("a usage line that was read"));
    });
}

pub fn watchdog_of(r: &Value) -> prw_dev::reader::watchdog::Watchdog {
    serde_json::from_value(r["watchdog"].clone()).unwrap_or_default()
}

pub fn watchdog(r: &mut Value, change: impl FnOnce(&mut prw_dev::reader::watchdog::Watchdog)) {
    let mut now = watchdog_of(r);
    change(&mut now);
    r["watchdog"] = serde_json::json!(now);
}

pub fn set_build_lock(r: &mut Value, lock: prw_dev::reader::originlock::BuildLock) {
    r["build_lock"] = serde_json::json!(Ok::<_, String>(lock));
}

pub fn set_stuck(r: &mut Value, rows: &[prw_dev::reader::stuck::StuckRow]) {
    r["stuck"] = serde_json::json!(rows);
}

pub fn set_unread(r: &mut Value, lines: &[&str]) {
    r["unread"] = serde_json::json!(lines);
}

pub fn next(r: &Value, lane: &str, i: usize) -> Value {
    r["queues"][lane]["rows"][i].clone()
}
