// The board window's own read of the dev state (the item "The board window reads the dev state itself in Rust", part 2):
// the files kept in memory and read again only when they change, and the fields that come from files alone made here
// and drawn over node's read, each typed: the holds (the pause, each runner's pause and "pause here", the Stop), Settings,
// the watchdog and the Antigravity quota (part 3; a value it does not know is an error, drawn red and counted in the header),
// then Sessions and the Log (part 4).
// holds.rs, settings.rs (with models.rs: the model rows), watchdog.rs (with doctors.rs and procs.rs) and quota.rs make them.
// usage.rs makes the Usage (part 12): cmds/usage/figures.rs makes the numbers the usage card shows, gaterule.rs gate.json, series.rs the week
// hour by hour; shares.rs each runner's share of the week from its sessions' logs.
// log.rs reads queue.log with its archive days; loglines.rs makes the Log card's lines of them.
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
// window starts no node (done, part 15). moment.rs is the moment a read is made at: the clock, the process table, the tmux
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
pub mod docsclock;
pub mod errors;
pub mod flight;
pub mod fold;
pub mod gaterule;
pub mod groomclock;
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
pub mod loglines;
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
pub mod ship;
mod shipped;
pub mod shipping;
pub mod series;
pub mod shares;
mod sizes;
pub mod stages;
pub mod stuck;
mod stuckstage;
pub mod checklog;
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
use crate::Error;
use serde_json::{json, Map, Value};
use std::path::Path;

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

/// The lanes' values as an object keyed as the read keys its lanes
fn by_key<T: serde::Serialize>(lanes: &[(&'static str, T)]) -> Value {
    Value::Object(lanes.iter().map(|(key, l)| ((*key).to_string(), json!(l))).collect())
}

/// queue.log's lines with its archive days, for the watchdog's last line
fn queue_log(kept: &mut Kept, file: &Path, now: &jiff::Zoned) -> Vec<String> {
    log::past_lines(kept, file, &now.strftime("%Y-%m-%d").to_string())
}

/// The fields of `read` that files alone give, made from the files in `tools`/state and Claude Code's config folder, now
pub fn overlay(kept: &mut Kept, tools: &Path, read: &mut Value) {
    overlay_at(kept, tools, &Moment::now(tools), read);
}

/// The same with Claude Code's config folder given twice: `home`, where the model rows' cache is, and `claude`, where its
/// session records and logs are
pub fn overlay_in(kept: &mut Kept, tools: &Path, home: &Path, claude: &Path, read: &mut Value) {
    let at = Moment { home: home.to_path_buf(), claude: claude.to_path_buf(), ..Moment::now(tools) };
    overlay_at(kept, tools, &at, read);
}

/// The same at the moment `at` (its clock, its process table, its panes, its files)
pub fn overlay_at(kept: &mut Kept, tools: &Path, at: &Moment, read: &mut Value) {
    let Some(read) = read.as_object_mut() else {
        return;
    };
    let state = tools.join("state");
    let (zoned, table, panes, claude) = (&at.zoned, &at.table, &at.panes[..], &at.claude);
    let held = holds::read_at(kept, &state, zoned);
    let set = settings::read(kept, &state, &tools.join("sessions"), &at.home);
    let log = queue_log(kept, &at.log, zoned);
    let now = zoned.timestamp();
    let mut dog = watchdog::read(kept, &state, &log, table, now.as_second());
    let people = sessions::read_in(kept, &sessions::Dirs::of(tools, claude), table, panes, &set.models, now);
    let lines = loglines::read(&log, at.log.is_file(), zoned);
    let quota = quota::read(kept, &state);
    let apart = lanes::split(&log);
    let used = usage::read_at(kept, tools, zoned, &at.gate);
    let whole = used.gate.mode == gaterule::Mode::Whole;
    let seen = runner::Inputs { table, panes, sessions: &people, held: &held, whole, now };
    let mut runners = runner::read_when(kept, tools, &apart, &seen, at.log.is_file());
    if held.stop.is_some() {
        runner::quiet(&mut runners);
    }
    // each build's last words (/progress prints them): its own transcript's, else the live log's when one session writes it
    let builders = people.runner.iter().filter(|s| matches!(s.label.as_str(), "build" | "plan")).count();
    for (_, r) in runners.iter_mut() {
        if let Some(b) = r.as_mut().ok().and_then(|r| r.building.as_mut()) {
            b.note = transcripts::note_of(claude, &b.pid).unwrap_or_else(|| if builders == 1 { building::live_note(&state) } else { String::new() });
        }
    }
    let built = buildcosts::read_at(kept, tools, claude, now);
    let usual = usual_builds(&apart);
    let still = table.as_ref().map_or(&[][..], Vec::as_slice); // a ps that failed made every runner an error: no lane to read
    let test_dir = sessions::work_of(tools).join("test");
    let with = flight::Inputs { tools, test_dir: &test_dir, runners: &runners, apart: &apart, log: &log, table: still, panes, sessions: &people, held: &held, built: &built, usual: &usual, watchdog: &dog.running };
    let record = tools::record(kept, &state);
    let mut flights = flight::read(kept, &with, now);
    let own = apart.iter().find(|(key, _)| *key == "tools").map_or(&[][..], |(_, l)| l.as_slice());
    flights.push(("tools", tools::read(kept, tools, &record, &people, &built, own, now)));
    let gone = doctors::Down { runners: &runners, flights: &flights, held: &held, table, panes, state: &state, now };
    doctors::down(&mut dog.full, &gone);
    let job = table.as_ref().map_err(Error::again).and_then(|t| testsjob::live(tools, &test_dir, t, &log)).and_then(|(failing_now, rerunning)| {
        testsjob::read_at(kept, &at.tests_job, &log, table, &testsjob::Around { now, latest: at.latest.as_deref().unwrap_or(""), failing_now, rerunning })
    });
    let found = errors::read(kept, tools, &log, at.log.is_file(), zoned);
    let released = releases::read(kept, tools, &log, zoned);
    let red = systems::read(&log, zoned);
    read.insert("holds".into(), json!(held));
    read.insert("settings".into(), json!(set));
    read.insert("watchdog".into(), json!(dog));
    read.insert("sessions".into(), json!(people));
    read.insert("log".into(), json!(lines));
    match &quota {
        Some(q) => read.insert("quota".into(), json!(q)),
        None => read.remove("quota"),
    };
    let unit = used.window_unit;
    let tools_build = people.runner.iter().find(|s| s.lane == "tools" && s.label == "build");
    let tools_spent = tools_build.and_then(|s| if let Ok(sessions::Cost::Units(u)) = s.cost { Some(u) } else { None });
    let prices = queue::Prices { built: &built, usual: &usual, unit, tools_ran: tools_build.map(|s| s.minutes), tools_spent };
    let queues = queue::read(kept, tools, &runners, &record, &prices, now);
    let queued: Vec<(&str, usize)> = queues.iter().map(|(key, l)| (*key, l.rows.len())).collect();
    let own = apart.iter().find(|(key, _)| *key == "queue").map_or(&[][..], |(_, l)| l.as_slice());
    let failed = stuck::own_failed(tools, &test_dir, still);
    let rows = stuck::rows(&stuck::Seen { runners: &runners, queued: &queued, lines: own, own_failed: &failed, dog: &dog, stop: held.stop.is_some() });
    let lock = originlock::read(kept, &state, now.as_second());
    let made = done::read(kept, tools);
    let lanes = made.lanes.iter().map(|(key, d)| ((*key).to_string(), json!(d))).collect();
    read.insert("done".into(), Value::Object(lanes));
    let (parked, later) = (parked::read(kept, tools), later::read(kept, tools));
    let waiting = waiting::read(&parked);
    let job_rows = jobrows::read(kept, tools, zoned, panes, &dog, &people.runner, &held);
    let shares = match table {
        Ok(alive) => shares::read(kept, tools, claude, alive, used.week_from(), zoned.time_zone()),
        Err(why) => Err(Error::Unread(format!("the sessions that run are not known: {why}"))),
    };
    let mut unread = done::unread(&made);
    unread.extend(held.unread());
    unread.extend(set.unread());
    unread.extend(dog.unread());
    unread.extend(people.unread());
    unread.extend(lines.as_ref().err().map(|why| format!("Log: {why}")));
    unread.extend(quota::unread(&quota));
    unread.extend(runner::unread(&runners));
    unread.extend(flight::unread(&flights));
    unread.extend(job.as_ref().err().map(|why| format!("Tests job: {why}")));
    unread.extend(errors::unread(&found));
    unread.extend(used.unread());
    unread.extend(shares.as_ref().err().map(|why| format!("Shares: {why}")));
    unread.extend(released.bad.iter().cloned());
    unread.extend(items::unread("Queue", &queues));
    unread.extend(items::unread("Parked", &parked));
    unread.extend(items::unread("Later", &later));
    unread.extend(waiting.unread());
    unread.extend(lock.as_ref().err().map(|why| format!("Builds: {why}")));
    read.insert("runners".into(), by_key(&runners));
    read.insert("flights".into(), by_key(&flights));
    read.insert("tests_job".into(), json!(job));
    read.insert("errors".into(), json!(found));
    read.remove("errors_counts"); // the counts are in the typed errors now
    read.insert("releases".into(), json!(released));
    read.insert("systems".into(), json!(red));
    read.insert("usage".into(), json!(used));
    read.insert("shares".into(), json!(shares));
    read.remove("web"); // the links' address comes from the clone (links.rs)
    read.insert("queues".into(), by_key(&queues));
    read.insert("parked".into(), by_key(&parked));
    read.insert("later".into(), by_key(&later));
    read.insert("waiting".into(), json!(waiting));
    read.insert("jobs".into(), json!(job_rows));
    read.insert("now".into(), json!(zoned.strftime("%H:%M").to_string()));
    read.insert("stuck".into(), json!(rows));
    read.insert("build_lock".into(), json!(lock));
    read.insert("unread".into(), json!(unread));
}

/// What each runner's builds usually take, minutes (the middle of its last 10), by lane key: the bug, tests and Refactor runners'
/// own, else the feature runner's; the tools runner's own alone
pub fn usual_builds(apart: &[(&'static str, Vec<String>)]) -> Vec<(&'static str, Option<f64>)> {
    let of = |key: &str| apart.iter().find(|(k, _)| *k == key).and_then(|(_, l)| ship::build_minutes(l)).filter(|m| *m != 0.0);
    let own = |key: &'static str| (key, of(key).or_else(|| of("queue")));
    let mut all = vec![("queue", of("queue")), own("bugs"), own("testfix"), ("tools", of("tools")), own("refactor")];
    for (key, _) in apart {
        if let Some((lane, _)) = crate::control::builder::of_key(key) {
            all.push((key, of(key).or_else(|| of(lane.1)).or_else(|| of("queue")))); // its own, else its lane's, else the queue's
        }
    }
    all
}
