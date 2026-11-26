pub mod agy;
mod boards;
pub mod buildcosts;
pub mod building;
pub mod buildspan;
mod claudes;
pub mod doctors;
pub mod done;
pub(crate) mod donegit;

/// How many times git was spawned on this thread, for the tests
pub fn git_runs() -> usize {
    donegit::runs()
}
pub mod checklog;
pub mod credit;
pub mod errors;
pub mod flight;
pub mod fold;
pub mod gateheld;
pub mod gaterule;
pub mod hang;
pub mod holds;
pub mod items;
pub mod jobclock;
pub mod jobrows;
pub(crate) mod jobs;
mod kept;
pub mod landed;
pub mod lanes;
pub mod laststep;
pub mod later;
pub mod log;
pub mod models;
pub mod moment;
pub mod order;
pub mod originlock;
pub mod parked;
pub mod parts;
pub mod partsrow;
pub mod procs;
pub mod queue;
pub mod releases;
pub mod runner;
pub mod runners;
pub mod series;
pub mod sessions;
pub mod settings;
pub mod shares;
pub mod ship;
mod shipped;
pub mod shipping;
mod sizes;
pub mod sources;
pub mod stagelog;
pub mod stages;
pub mod stuck;
pub mod suitelog;
pub mod systems;
pub mod testsjob;
pub mod tools;
pub mod transcripts;
pub mod usage;
pub mod vipneeds;
pub mod waiting;
pub mod watchdog;
pub mod when;

pub use kept::Kept;
pub use moment::Moment;
use serde_json::{Map, Value};

/// "HH:MM" of a stamp's characters 11 to 16, as JavaScript's slice(11, 16) cuts it
pub(crate) fn hm_of(stamp: &str) -> String {
    stamp.chars().skip(11).take(5).collect()
}

/// A field's text, "" when it is missing or no text
pub(crate) fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

/// A plain object, or an empty one for anything else
pub(crate) fn record(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}
