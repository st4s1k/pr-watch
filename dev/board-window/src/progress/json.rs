// What `prw-dev progress <tools> --json` prints: the names the runner reads (runner/ts/boardread.mjs, for the usage gate's
// ask before each build, the dev health check and the error watch), made from the same typed read the window draws. The
// feature runner's block is at the top, as it was in the TypeScript reader's data: runner, building, queue; the bug, tests and
// Refactor runners' under bugs, testfix and refactor; the tools runner's under tools. A value that could not be read is null here, and
// the runner's reader looks at what it has.
use super::extra::Extra;
use crate::read;
use crate::reader::lanes::Stopped;
use crate::reader::queue::QueueRow;
use crate::reader::runner::{Runner, State};
use crate::reader::stages::StageName;
use crate::reader::sessions::Cost;
use crate::reader::settings::Source;
use serde_json::{json, Map, Value};

/// A session's cost in M units, null when it is not known or is not units (an Antigravity session's tokens)
fn units(cost: &Result<Cost, String>) -> Value {
    match cost {
        Ok(Cost::Units(u)) => json!(u),
        _ => Value::Null,
    }
}

fn stopped(s: &Option<Stopped>) -> Value {
    s.as_ref().map_or(Value::Null, |s| json!({"time": s.time, "item": s.item, "why": s.why, "said": s.said}))
}

/// A lane's list: its items' title, whether it builds, what it is expected to cost and what it spent so far (`spent`: what the
/// row being built spent, when the row's own is not the answer)
fn queue(r: &Value, key: &str, spent: impl Fn(&QueueRow) -> Option<f64>) -> Value {
    let rows = read::queue(r, key).rows;
    let next: Vec<Value> = rows.iter().map(|i| json!({"title": i.title, "building": i.building, "cost": i.cost, "spent": spent(i)})).collect();
    json!({"next": next, "count": rows.len()})
}

/// A runner's block: whether it runs, why it stopped, what it builds; null for a runner that could not be read
fn block(r: &Value, key: &str) -> Value {
    match read::runner(r, key) {
        Ok(Runner { running, stopped: s, building, .. }) => json!({
            "runner": {"running": running, "stopped": stopped(&s)},
            "building": building.map(|b| json!({"item": b.item, "cost": units(&b.cost)})),
            "queue": queue(r, key, |i| i.spent),
        }),
        Err(_) => Value::Null,
    }
}

/// The tools runner's block: its queue, its runner (running, state, the item it builds) and its item in flight (its stage)
fn tools(r: &Value, more: &Extra) -> Value {
    let record = more.tools_record.as_ref().ok().and_then(Option::as_ref);
    // what its item spent: its build session's cost so far; in its check, with no session, all of its cost
    let session = read::sessions(r).runner.into_iter().find(|s| s.lane == "tools" && s.label == "build");
    let in_check = session.is_none() && record.is_some_and(|f| f.stage == StageName::Check);
    let own = session.map_or(0.0, |s| if let Ok(Cost::Units(u)) = s.cost { u } else { 0.0 });
    let spent = |i: &QueueRow| if !i.building { None } else if in_check { i.cost } else { i.cost.map(|_| own) };
    let runner = read::runner(r, "tools").ok().map(|run| {
        let state = format!("{:?}", run.state).to_lowercase();
        let item = if run.state == State::Building { record.map_or(String::new(), |f| f.item.clone()) } else { String::new() };
        json!({"running": run.running, "state": state, "item": item, "stopped": stopped(&run.stopped)})
    });
    json!({
        "queue": queue(r, "tools", spent),
        "runner": runner,
        "flight": record.map(|f| json!({"item": f.item, "stage": f.stage.word().to_lowercase(), "note": f.note})),
    })
}

/// Each runner's source, by the settings' keys: "" for the feature runner
fn settings(r: &Value) -> Value {
    let all = read::settings(r);
    let word = |s: &Result<Source, String>| match s {
        Ok(Source::Subscription) => json!("subscription"),
        Ok(Source::Api) => json!("api"),
        Ok(Source::Antigravity) => json!("antigravity"),
        Err(_) => Value::Null,
    };
    Value::Object(all.lanes.iter().map(|(key, l)| (key.clone(), json!({"source": word(&l.source)}))).collect::<Map<_, _>>())
}

/// The data the runner's readers take
pub fn make(r: &Value, more: &Extra) -> Value {
    let usage = read::usage(r);
    let set = read::settings(r);
    let feature = block(r, "queue");
    let sessions: Vec<Value> = read::sessions(r).runner.iter().map(|s| json!({"lane": s.lane, "label": s.label, "cost": units(&s.cost)})).collect();
    json!({
        "now": r["now"],
        "usage": {"week_unit": usage.week_unit},
        "api_credit": set.api_credit,
        "antigravity_on": set.antigravity_on,
        "antigravity_until": set.antigravity_until.ok().flatten(),
        "settings": settings(r),
        "runner": feature["runner"],
        "building": feature["building"],
        "queue": feature["queue"],
        "bugs": block(r, "bugs"),
        "testfix": block(r, "testfix"),
        "refactor": block(r, "refactor"),
        "tools": tools(r, more),
        "sessions": {"runner": sessions},
        "not_applied": more.not_applied,
        "stuck": stuck(r),
    })
}

/// What is stuck: the window's rows, and the watchdog off while the runner runs and nobody pressed Stop (Status says it itself in
/// the window; the runners' error watch hears it here)
fn stuck(r: &Value) -> Value {
    let mut rows = r["stuck"].as_array().cloned().unwrap_or_default();
    let off = matches!(read::watchdog(r).running, Ok(false));
    if off && read::runner(r, "queue").is_ok_and(|x| x.running) && read::holds(r).stop.is_none() {
        rows.push(json!({"key": "watchdog-off", "tone": "warning", "what": "the watchdog is not running", "since": ""}));
    }
    Value::Array(rows)
}
