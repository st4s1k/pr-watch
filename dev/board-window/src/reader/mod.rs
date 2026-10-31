// The board window's own read of the dev state (the item "The board window reads the dev state itself in Rust", part 2):
// the files kept in memory and read again only when they change, and the fields that come from files alone made here
// and drawn over node's read, each typed: the holds (the pause, each runner's pause and "pause here", the Stop), Settings,
// the watchdog and the Antigravity quota (part 3; a value it does not know is an error, drawn red and counted in the header).
// holds.rs, settings.rs (with models.rs: the model rows), watchdog.rs (with doctors.rs and procs.rs) and quota.rs make them.
// usage.rs makes the usage fields that files alone give (the gate's points, gap, resume and hold, the units); usageline.rs the numbers of usage's kept line.
// log.rs reads queue.log with its archive days.
// procs.rs reads the process table (ps) and tells the trees under a runner's session (part 3, not drawn yet).
// ship.rs reads queue.log for what builds, pushes and releases take, and the item built and not pushed yet (part 3).
// runners.rs takes a release being cut, a test rerun and a planned restart from the table (part 3).
// done.rs reads every lane's Done from the queue branch's done and part commits (donegit.rs: its git calls), typed.
// items.rs reads an item file, typed and checked as devboard/hooks/reader/item.ts checks it; parked.rs and later.rs make
// every lane's Parked and Later rows from them; waiting.rs the Waiting card's inbox, groom, docs sweep and "Needs your
// answer"; when.rs says a time.
// Later parts take the rest (processes, queue, sessions ...) until the window starts no node. A field node also makes
// (the usage ones) is the twin of one in devboard/hooks/reader/ (the agreement test, tests/reader.rs, holds both to the
// same board data); the holds, Settings, Done, Parked, Later and Waiting have no twin any more: node does not make them
// for the window.
pub mod doctors;
pub mod done;
mod donegit;
pub mod holds;
pub mod items;
mod kept;
pub mod later;
pub mod log;
pub mod parked;
pub mod procs;
pub mod runners;
pub mod models;
pub mod quota;
pub mod settings;
pub mod ship;
mod usage;
mod usageline;
pub mod waiting;
pub mod watchdog;
pub mod when;

pub use kept::Kept;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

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

/// queue.log's lines with its archive days, for the watchdog's last line
fn queue_log(kept: &mut Kept, state: &Path) -> Vec<String> {
    log::past_lines(kept, &state.join("queue.log"), &jiff::Zoned::now().strftime("%Y-%m-%d").to_string())
}

/// The fields of `read` that files alone give, made from the files in `tools`/state and Claude Code's config folder
pub fn overlay(kept: &mut Kept, tools: &Path, read: &mut Value) {
    let home = std::env::var_os("CLAUDE_CONFIG_DIR").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    overlay_in(kept, tools, &home, read);
}

/// The same with Claude Code's config folder (`home`: the model rows' cache) given
pub fn overlay_in(kept: &mut Kept, tools: &Path, home: &Path, read: &mut Value) {
    let Some(read) = read.as_object_mut() else {
        return;
    };
    let state = tools.join("state");
    let held = holds::read(kept, &state);
    if held.stop.is_some() {
        holds::quiet(read);
    }
    let set = settings::read(kept, &state, &tools.join("sessions"), home);
    let log = queue_log(kept, &state);
    let dog = watchdog::read(kept, &state, &log, &procs::ps(), jiff::Timestamp::now().as_second());
    let quota = quota::read(kept, &state);
    read.insert("holds".into(), json!(held));
    read.insert("settings".into(), json!(set));
    read.insert("watchdog".into(), json!(dog));
    match &quota {
        Some(q) => read.insert("quota".into(), json!(q)),
        None => read.remove("quota"),
    };
    if let Some(u) = read.get_mut("usage") {
        usage::overlay(kept, tools, u);
    }
    let made = done::read(kept, tools);
    let lanes = made.lanes.iter().map(|(key, d)| ((*key).to_string(), json!(d))).collect();
    read.insert("done".into(), Value::Object(lanes));
    let (parked, later) = (parked::read(kept, tools), later::read(kept, tools));
    let waiting = waiting::read(kept, tools, &parked);
    let mut unread = done::unread(&made);
    unread.extend(held.unread());
    unread.extend(set.unread());
    unread.extend(dog.unread());
    unread.extend(quota::unread(&quota));
    unread.extend(items::unread("Parked", &parked));
    unread.extend(items::unread("Later", &later));
    unread.extend(waiting.unread());
    read.insert("parked".into(), by_key(&parked));
    read.insert("later".into(), by_key(&later));
    read.insert("waiting".into(), json!(waiting));
    read.insert("unread".into(), json!(unread));
}
