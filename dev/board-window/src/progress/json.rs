// What `prw-dev progress <tools> --json` prints: the names the runners' error watch (src/errors/runner.rs) and the dev
// health check take in their own process (`data`), made from the same typed read the window draws. Usage, the settings, the
// sessions and a lane's rows are not here: the gate and the loops take them from that typed read itself. The feature runner's
// block is at the top: runner, building, queue; the bug, tests and Refactor runners' under bugs, testfix and refactor; the
// tools runner's under tools. A value that could not be read is null here, and its reader looks at what it has.
use super::extra::Extra;
use crate::read;
use crate::reader::lanes::Stopped;
use crate::reader::runner::{Runner, State};
use serde_json::{json, Value};

fn stopped(s: &Option<Stopped>) -> Value {
    s.as_ref().map_or(Value::Null, |s| json!({"time": s.time, "item": s.item, "why": s.why, "said": s.said}))
}

/// A lane's list: how many items it holds
fn queue(r: &Value, key: &str) -> Value {
    json!({"count": read::queue(r, key).rows.len()})
}

/// A runner's block: whether it runs, why it stopped, what it builds; null for a runner that could not be read
fn block(r: &Value, key: &str) -> Value {
    match read::runner(r, key) {
        Ok(Runner { running, stopped: s, building, .. }) => json!({
            "runner": {"running": running, "stopped": stopped(&s)},
            "building": building.map(|b| json!({"item": b.item})),
            "queue": queue(r, key),
        }),
        Err(_) => Value::Null,
    }
}

/// The tools runner's block: its queue, its runner (running, state, the item it builds) and its item in flight (its stage)
fn tools(r: &Value, more: &Extra) -> Value {
    let record = more.tools_record.as_ref().ok().and_then(Option::as_ref);
    let runner = read::runner(r, "tools").ok().map(|run| {
        let state = format!("{:?}", run.state).to_lowercase();
        let item = if run.state == State::Building { record.map_or(String::new(), |f| f.item.clone()) } else { String::new() };
        json!({"running": run.running, "state": state, "item": item, "stopped": stopped(&run.stopped)})
    });
    json!({
        "queue": queue(r, "tools"),
        "runner": runner,
        "flight": record.map(|f| json!({"item": f.item, "stage": f.stage.word().to_lowercase(), "note": f.note})),
    })
}

/// The data the error watch and the health check take
pub fn make(r: &Value, more: &Extra) -> Value {
    let feature = block(r, "queue");
    json!({
        "runner": feature["runner"],
        "building": feature["building"],
        "queue": feature["queue"],
        "bugs": block(r, "bugs"),
        "testfix": block(r, "testfix"),
        "refactor": block(r, "refactor"),
        "tools": tools(r, more),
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
