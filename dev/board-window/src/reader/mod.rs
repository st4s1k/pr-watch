// The board window's own read of the dev state (the item "The board window reads the dev state itself in Rust", part 2):
// the files kept in memory and read again only when they change, and the fields that come from files alone (the pause,
// each runner's pause and "pause here", the Stop, the settings, the API credit) made here and drawn over node's read.
// usage.rs makes the usage fields that files alone give (the gate's points, gap, resume and hold, the units); usageline.rs the numbers of usage's kept line.
// log.rs reads queue.log with its archive days (not drawn yet: the later parts use it).
// procs.rs reads the process table (ps) and tells the trees under a runner's session (part 3, not drawn yet).
// ship.rs reads queue.log for what builds, pushes and releases take, and the item built and not pushed yet (part 3).
// runners.rs takes a release being cut, a test rerun and a planned restart from the table (part 3).
// watchdog.rs takes what the watchdog said, from queue.log (part 3).
// doctors.rs takes the doctors the lanes used in 12 h, from the lanes' files (part 3).
// done.rs reads every lane's Done from the queue branch's done and part commits (donegit.rs: its git calls), typed.
// items.rs reads an item file, typed and checked as devboard/hooks/reader/item.ts checks it; parked.rs and later.rs make
// every lane's Parked and Later rows from them; waiting.rs the Waiting card's inbox, groom and docs sweep; when.rs says a time.
// Later parts take the rest (processes, queue, sessions ...) until the window starts no node. Each field is the twin of
// one in devboard/hooks/reader/ (the agreement test, tests/reader.rs, holds both to the same board data); the Done,
// Parked, Later and Waiting rows have no twin any more: node does not make them.
pub mod doctors;
pub mod done;
mod donegit;
pub(crate) mod holds;
pub mod items;
mod kept;
pub mod later;
pub mod log;
pub mod parked;
pub mod procs;
pub mod runners;
mod settings;
pub mod ship;
mod usage;
mod usageline;
pub mod waiting;
pub mod watchdog;
pub mod when;

pub use kept::Kept;
use serde_json::{json, Map, Value};
use std::path::Path;

/// "HH:MM" of a stamp's characters 11 to 16, as JavaScript's slice(11, 16) cuts it
pub(crate) fn hm_of(stamp: &str) -> String {
    stamp.chars().skip(11).take(5).collect()
}

/// A whole number as a JSON integer, else a fraction: the way node prints it
pub(crate) fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// A plain object, or an empty one for anything else
pub(crate) fn record(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

/// The lanes' rows as an object keyed as the read keys its lanes
fn by_key<T: serde::Serialize>(lanes: &[(&'static str, items::Listed<T>)]) -> Value {
    Value::Object(lanes.iter().map(|(key, l)| ((*key).to_string(), json!(l))).collect())
}

/// The fields of `read` that files alone give, made from the files in `tools`/state
pub fn overlay(kept: &mut Kept, tools: &Path, read: &mut Value) {
    let Some(read) = read.as_object_mut() else {
        return;
    };
    let state = tools.join("state");
    let h = holds::read(kept, &state);
    read.insert("pause".into(), holds::pause(kept, &state, &h));
    read.insert("lane_pauses".into(), holds::lane_pauses(&h));
    read.insert("pause_at".into(), holds::pause_at(kept, &state));
    let stop = holds::stop(kept, &state);
    if !stop.is_null() {
        holds::quiet(read);
    }
    read.insert("stop".into(), stop);
    read.insert("settings".into(), settings::settings(kept, &state));
    read.insert("by_size".into(), settings::by_size(kept, &state));
    match settings::credit(kept, &state) {
        Some(c) => read.insert("credit".into(), c),
        None => read.remove("credit"),
    };
    read.insert(
        "api_credit".into(),
        json!(kept.read(&state.join("api-key.on")).is_some()),
    );
    read.insert(
        "antigravity_on".into(),
        json!(kept.read(&state.join("antigravity.on")).is_some()),
    );
    let until = kept
        .read(&state.join("antigravity-until"))
        .and_then(|t| t.trim().parse::<i64>().ok())
        .filter(|n| *n != 0);
    read.insert("antigravity_until".into(), json!(until));
    if let Some(u) = read.get_mut("usage") {
        usage::overlay(kept, tools, u);
    }
    let made = done::read(kept, tools);
    let lanes = made.lanes.iter().map(|(key, d)| ((*key).to_string(), json!(d))).collect();
    read.insert("done".into(), Value::Object(lanes));
    let (parked, later, waiting) = (parked::read(kept, tools), later::read(kept, tools), waiting::read(kept, tools));
    let mut unread = done::unread(&made);
    unread.extend(items::unread("Parked", &parked));
    unread.extend(items::unread("Later", &later));
    unread.extend(waiting.unread());
    read.insert("parked".into(), by_key(&parked));
    read.insert("later".into(), by_key(&later));
    read.insert("waiting".into(), json!(waiting));
    read.insert("unread".into(), json!(unread));
}
