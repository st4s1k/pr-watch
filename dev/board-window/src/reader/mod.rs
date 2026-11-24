// The board window's own read of the dev state (the item "The board window reads the dev state itself in Rust", part 2):
// the files kept in memory and read again only when they change, and the fields that come from files alone made here
// and drawn over node's read, each typed: the holds (the pause, each runner's pause and "pause here", the Stop), Settings,
// the watchdog and the Antigravity quota (part 3; a value it does not know is an error, drawn red and counted in the header),
// then Sessions and the Log (part 4).
// holds.rs, settings.rs (with models.rs: the model rows), watchdog.rs (with doctors.rs and procs.rs) and quota.rs make them.
// usage.rs makes the Usage (part 12): cmds/usage/figures.rs makes the numbers the usage card shows, gaterule.rs gate.json, series.rs the week
// hour by hour; shares.rs each runner's share of the week from its sessions' logs.
// log.rs reads queue.log with its archive days and makes the Log card's lines of them.
// sessions.rs makes the Sessions card: the runners' sessions with what each cost so far, where it runs and on which model
// (transcripts.rs reads Claude's logs, the places kept in state/.progress-board-costs.json), and with claudes.rs yours and
// the others on this Mac and Clean up.
// procs.rs reads the process table (ps) and tells the trees under a runner's session (part 3).
// ship.rs reads queue.log for what builds, pushes and releases take, and the item built and not pushed yet (part 3).
// runners.rs takes a release being cut, a test rerun and a planned restart from the table (part 3).
// runner.rs makes each runner's state, one enum for all five, from lanes.rs (a runner's own lines of queue.log, with
// jobs.rs: the tests job's), building.rs (the item it builds and its session) and shipping.rs (the item it ships): part 5.
// queue.rs makes every lane's Queue rows in the order the runner picks them (order.rs), with what each is expected to
// cost and take (buildcosts.rs): part 6, the Tools lane's too (part 8).
// done.rs reads every lane's Done from the queue branch's done and part commits (donegit.rs: its git calls), typed.
// items.rs reads an item file, typed and checked as devboard/hooks/reader/item.ts checked it; parked.rs and later.rs make
// every lane's Parked and Later rows from them; waiting.rs "Needs your
// answer"; when.rs says a time.
// flight.rs makes the In flight of the Features, Bugs, Tests and Refactor lanes (hang.rs: when a stage is stuck; stages.rs, buildspan.rs
// and parts.rs: its words), tools.rs the Tools lane's, queue and flight, from the record whoever builds writes (part 7 and 8).
// testsjob.rs makes the tests job (jobs.rs: its runs in queue.log) and suitelog.rs a release's suite log (part 9).
// errors.rs (with landed.rs) makes the Errors card, releases.rs (with boards.rs) the Released card and systems.rs the red
// systems of the daily run (parts 10 and 11). stuck.rs makes the stuck rows (doctors.rs says which lane out of doctors is
// down), originlock.rs the build lock, and the overlay the time of the header (part 13). Later parts take the rest until the
// window starts no node (done, part 15). moment.rs is the moment a read is made at and makes the overlay of it: the clock, the process table, the tmux
// panes and the paths of the files a check of a state names; a test reads a saved state folder at a made-up time with it.
// progress/ prints the same read as /progress's lines and, with --json, the names the health check and the error watch read.
pub mod building;
pub mod buildcosts;
pub mod buildspan;
mod boards;
mod claudes;
pub mod agy;
pub mod doctors;
pub mod done;
pub(crate) mod donegit;

/// How many times git was spawned on this thread, for the tests
pub fn git_runs() -> usize {
    donegit::runs()
}
pub mod errors;
pub mod flight;
pub mod fold;
pub mod gaterule;
pub mod gateheld;
pub mod hang;
pub mod holds;
pub mod items;
pub mod jobclock;
pub mod jobrows;
pub(crate) mod jobs;
mod kept;
pub mod lanes;
pub mod landed;
pub mod later;
pub mod laststep;
pub mod log;
pub mod order;
pub mod originlock;
pub mod parked;
pub mod parts;
pub mod partsrow;
pub mod procs;
pub mod queue;
pub mod vipneeds;
pub mod releases;
pub mod runner;
pub mod runners;
pub mod models;
pub mod moment;
pub mod quota;
pub mod sessions;
pub mod settings;
pub mod sources;
pub mod ship;
mod shipped;
pub mod shipping;
pub mod series;
pub mod shares;
mod sizes;
pub mod stagelog;
pub mod stages;
pub mod stuck;
pub mod checklog;
pub mod credit;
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

