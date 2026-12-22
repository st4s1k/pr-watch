pub mod agy;
mod boards;
mod brainlog;
pub mod buildcosts;
pub mod building;
pub mod buildspan;
mod claudes;
pub mod cloudcompare;
pub mod doctors;
pub mod done;
mod donecommits;
pub(crate) mod donegit;

pub fn git_runs() -> usize {
    donegit::runs()
}
pub fn plain_calls() -> usize {
    crate::room::plains()
}
pub fn quota_span_reads() -> usize {
    buildcosts::quota_span_reads()
}
pub mod checklog;
pub mod credit;
pub mod errors;
pub mod estimate;
pub mod flight;
pub mod fold;
pub mod followline;
pub mod gateheld;
pub mod gaterule;
pub mod handorder;
pub mod hang;
pub mod holds;
pub mod itemcosts;
pub mod items;
pub mod jobclock;
pub mod jobrows;
pub mod jobs;
pub mod kept;
pub mod landed;
pub mod lanes;
pub mod laststep;
pub mod later;
pub mod listings;
pub mod log;
pub mod models;
pub mod moment;
pub mod order;
pub mod originlock;
pub mod parked;
pub mod parts;
pub mod partsrow;
pub mod planstep;
pub mod prices;
pub mod priorityneeds;
pub mod procs;
pub mod queue;
pub mod quota;
pub mod quotabackfill;
pub mod releases;
pub mod runner;
pub mod runners;
pub mod series;
pub mod sessionlog;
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
pub mod waiting;
pub mod watchdog;
pub mod when;

pub use kept::Kept;
pub use moment::{Moment, MomentEnv};
use serde_json::{Map, Value};

pub(crate) fn hm_of(stamp: &str) -> String {
    stamp.chars().skip(11).take(5).collect()
}

pub(crate) fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

pub(crate) fn record(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}
