// Each runner's state (the read in Rust, part 5): one enum for all six runners (restarting, stopped, off, stopping,
// paused, building, shipping, running, waiting), made the same way for each from its process, its own lines in queue.log,
// the hold files and what it builds and ships. It was laneRunner() in devboard/hooks/reader/building.ts, the feature
// runner's block in progress.ts and runner() in tools.ts. A runner whose
// state cannot be read is an Err with its reason, shown in red and counted in the header, never "Not running".
use super::building::{self, Building};
use super::flight::By;
use super::gateheld::GatePause;
use super::holds::Holds;
use super::lanes::{self, Stopped};
use super::procs::{self, Proc};
use super::runners::{planned, releasing};
use super::sessions::Sessions;
use super::shipping::{self, Ship};
use super::stages::StageName;
use super::tools;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::builder::LaneBuilder;
use crate::Error;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

/// What a runner is doing, the same words for all six
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum State {
    Restarting,
    Stopped,
    Off,
    Stopping,
    Paused,
    Building,
    Shipping,
    Running,
    Waiting,
}

/// A runner: whether it runs, what it does, why it waits or stopped, what it builds and what it ships
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Runner {
    /// Its loop runs, or it is in a planned restart
    pub running: bool,
    pub state: State,
    /// The usage gate holds its builds (none for the feature runner when the gate says the whole week)
    pub paused: Option<GatePause>,
    /// Why it stopped; none while it runs, or after a stop that is no fault when you stopped everything
    pub stopped: Option<Stopped>,
    /// How many Bugs the feature runner waits for (state/.queue-bugs-wait)
    pub bugs_wait: u32,
    pub building: Option<Building>,
    pub ship: Option<Ship>,
}

/// A runner's place in the table: its key in the read, its tmux session, how its loop is told, what idle looks like
struct Row {
    key: &'static str,
    tmux: &'static str,
    /// The command of its loop; the feature runner's also a push, ship or fix by hand
    alive: &'static str,
    /// The file in state/ that says it has nothing to do; none: it always has time to wait
    idle: Option<&'static str>,
    /// What its last line says when its queue is empty
    empty: &'static str,
    /// Its builder number: 1 for a lane's own runner, 2 or more for a builder the lane added
    n: u32,
    /// The state name its stop goes by (a builder shares its lane's)
    stop: &'static str,
}

const ROWS: [Row; 5] = [
    Row {
        key: "queue",
        tmux: "pr-watch-queue",
        alive: r"^[^ ]*/target/release/prw-dev run (loop|push|ship|fix)( |$)",
        idle: None,
        empty: "",
        n: 1,
        stop: "queue",
    },
    Row {
        key: "bugs",
        tmux: "pr-watch-bugs",
        alive: r"prw-dev run loop",
        idle: Some(".bugs-idle"),
        empty: "no bugs queued",
        n: 1,
        stop: "bugs",
    },
    Row {
        key: "testfix",
        tmux: "pr-watch-testfix",
        alive: r"prw-dev run loop",
        idle: Some(".testfix-idle"),
        empty: "no tests queued",
        n: 1,
        stop: "testfix",
    },
    Row {
        key: "tools",
        tmux: "pr-watch-tools-runner",
        alive: r"prw-dev run loop",
        idle: Some(".tools-idle"),
        empty: "",
        n: 1,
        stop: "tools",
    },
    Row {
        key: "refactor",
        tmux: "pr-watch-refactor",
        alive: r"prw-dev run loop",
        idle: Some(".refactor-idle"),
        empty: "no Refactor items queued",
        n: 1,
        stop: "refactor",
    },
];

/// The five runners, then one row per builder 2 or more (its lane's, by its key, its tmux and its stop)
fn rows(builders: &[LaneBuilder]) -> Vec<Row> {
    let mut all: Vec<Row> = ROWS.into();
    all.extend(builders.iter().map(|b| {
        Row {
            key: b.key(),
            tmux: LaneBuilder::kept(LaneBuilder::tmux(b.row.4, b.n)),
            alive: r"prw-dev run loop",
            idle: None,
            empty: ROWS
                .iter()
                .find(|r| r.stop == b.row.1)
                .map_or("", |r| r.empty),
            n: b.n,
            stop: b.row.1,
        }
    }));
    all
}

/// A runner's tmux session name from its key in the read (a builder's too)
pub(crate) fn tmux_of(key: &str) -> Option<&'static str> {
    if let Some(r) = ROWS.iter().find(|r| r.key == key) {
        return Some(r.tmux);
    }
    LaneBuilder::of_key(key).map(|b| LaneBuilder::kept(LaneBuilder::tmux(b.row.4, b.n)))
}

/// The processes under each runner's tmux session, one for each of the read keys `keys`
pub fn trees(table: &[Proc], panes: &[(String, String)], keys: &[&str]) -> Vec<HashSet<String>> {
    let tmuxes: Vec<&str> = keys.iter().map(|k| tmux_of(k).unwrap_or("")).collect();
    procs::trees_in(table, panes, &tmuxes)
}

/// What a read of the runners needs: the tables and files it looks in
struct World<'a> {
    state: &'a Path,
    repo: &'a Path,
    table: &'a [Proc],
    rows: Vec<Row>,
    trees: Vec<HashSet<String>>,
    sessions: &'a Sessions,
    held: &'a Holds,
    now: Timestamp,
}

/// Whether the runner's loop runs: a lane's runner's under its own tmux tree; the feature runner's under none of the bug,
/// tests, tools or Refactor runners' (a push or ship by hand counts)
fn alive(w: &World, i: usize) -> bool {
    let found = Regex::new(w.rows[i].alive).expect("a fixed pattern");
    let mine = |pid: &str| match i {
        0 => !w.trees[1..].iter().any(|t| t.contains(pid)),
        _ => w.trees[i].contains(pid),
    };
    w.table
        .iter()
        .any(|p| found.is_match(&p.command) && mine(&p.pid))
}

/// The tools runner builds while its record says a build, check or merge by the runner itself (a record it cannot read says
/// nothing: its lane shows why)
fn tools_builds(kept: &mut Kept, state: &Path) -> bool {
    let Ok(Some(r)) = tools::record(kept, state) else {
        return false;
    };
    r.by == By::Runner
        && matches!(
            r.stage,
            StageName::Build | StageName::Check | StageName::Merge
        )
}

/// Why the tools runner ended: its stop, else a word of its own (its lines after its last "started:")
fn tools_stop(kept: &mut Kept, lines: &[String]) -> Option<Stopped> {
    let last = lines.last()?;
    let began = lines
        .iter()
        .rposition(|l| lanes::text(l).starts_with("started:"))
        .map_or(0, |i| i + 1);
    lanes::stopped(kept, &lines[began..]).or_else(|| {
        Some(Stopped {
            item: String::new(),
            why: format!(
                "it ended with no word of its own (last: {})",
                lanes::text(last)
            ),
            said: String::new(),
            time: last.get(11..16).unwrap_or("").to_string(),
        })
    })
}

/// A runner's whole read, or why a part of it failed
fn one(
    kept: &mut Kept,
    w: &World,
    i: usize,
    lines: &[String],
    gate: Option<&GatePause>,
    gated: bool,
) -> Result<Runner, Error> {
    let row = &w.rows[i];
    let (lane, tools) = (if i == 0 { "" } else { row.key }, i == 3);
    let (alive, stop_file) = (alive(w, i), w.held.stops.contains_key(row.stop)); // a builder shares its lane's stop
    let restarting =
        planned(w.state, row.tmux, w.now.into()) && (!alive || stop_file || row.n >= 2); // a builder keeps its restart though builder 1 cleared the shared stop
    let last = lines.last().map_or("", String::as_str);
    let stopped = match (alive || restarting, tools) {
        (true, _) => None,
        (false, true) => tools_stop(kept, lines),
        (false, false) => lanes::stopped(kept, lines),
    };
    let building = building::of(lane, &w.sessions.runner, lines, w.table, w.now).or_else(|| {
        if alive && !tools {
            building::started(lines, w.now)
        } else {
            None
        }
    });
    let ship = if tools { None } else { ship_of(w, i, lines)? };
    let building_now = if tools {
        tools_builds(kept, w.state)
    } else {
        building.is_some()
    };
    let lane_id = match row.stop {
        "queue" => "app",
        "testfix" => "tests",
        other => other,
    };
    let asleep = gated && w.held.gate_wait.iter().any(|id| id == lane_id);
    let paused = if asleep {
        Some(gate.cloned().unwrap_or_default())
    } else {
        gate.cloned().filter(|_| gated && building_now)
    }; // asleep in the gate's wait, or building on while it is shut
    let shipping_now = ship.as_ref().is_some_and(Ship::shipping);
    let idle = match row.idle {
        None => true,
        Some(file) => {
            (!row.empty.is_empty() && last.contains(row.empty))
                || (kept.read(&w.state.join(file)).is_some())
        }
    };
    let state = if restarting {
        State::Restarting
    } else if !alive {
        if stopped.is_some() {
            State::Stopped
        } else {
            State::Off
        }
    } else if stop_file {
        State::Stopping
    } else if building_now {
        State::Building // a build begun before the gate shut goes on: the pause stays in `paused`
    } else if paused.is_some() {
        State::Paused
    } else if shipping_now {
        State::Shipping
    } else if lanes::lock_wait(lines) || !idle {
        State::Running // at the ship lock: not waiting for an item
    } else {
        State::Waiting
    };
    let bugs_wait = if i == 0 {
        kept.read(&w.state.join(".queue-bugs-wait"))
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(0)
    } else {
        0
    };
    Ok(Runner {
        running: alive || restarting,
        state,
        paused,
        stopped,
        bugs_wait,
        building,
        ship,
    })
}

/// What the runner ships: the release being cut now (the feature runner's: one of no other runner's) and a ship that runs
/// now under its tmux session
fn ship_of(w: &World, i: usize, lines: &[String]) -> Result<Option<Ship>, Error> {
    let none = HashSet::new();
    let others: HashSet<String> = w.trees[1..].iter().flatten().cloned().collect();
    let rel = if i == 0 {
        releasing(w.table, &others, false, &none)
    } else {
        releasing(w.table, &w.trees[i], true, &none)
    };
    let run = procs::ship_run(w.table, &w.trees[i]);
    shipping::read(
        w.repo,
        lines,
        rel.as_ref(),
        run.as_ref(),
        w.rows[i].stop != "testfix",
        w.now,
    )
}

/// What the runners are read from, besides their own lines
pub struct Inputs<'a> {
    /// Every process now, or why ps could not say
    pub table: &'a Result<Vec<Proc>, Error>,
    /// Every tmux pane now (procs::panes)
    pub panes: &'a [(String, String)],
    pub sessions: &'a Sessions,
    pub held: &'a Holds,
    /// The usage gate's hold now (usage.held): none when it holds nothing
    pub gate: Option<GatePause>,
    /// The runners whose lane is on Antigravity, by the keys of this read ("queue" the feature runner): the gate does not hold them
    pub agy: &'a [String],
    pub now: Timestamp,
}

/// The runners, keyed as the read keys its lanes: the five (queue, bugs, testfix, tools, refactor), then builders 2..n. `lines`: each runner's own lines
/// (lanes::split). A process table or log that cannot be read is every runner's error
pub fn read(
    kept: &mut Kept,
    tools: &Path,
    lines: &[(&'static str, Vec<String>)],
    with: &Inputs,
) -> Vec<(&'static str, Result<Runner, Error>)> {
    read_when(
        kept,
        tools,
        lines,
        with,
        DevHome::of(&tools).join("state/queue.log").is_file(),
    )
}

/// The same with whether queue.log is there given (a check of a state may name another)
pub fn read_when(
    kept: &mut Kept,
    tools: &Path,
    lines: &[(&'static str, Vec<String>)],
    with: &Inputs,
    log_there: bool,
) -> Vec<(&'static str, Result<Runner, Error>)> {
    let state = DevHome::of(&tools).join("state");
    let sessions = kept.read(&state.join("sessions.json")).unwrap_or_default();
    let rows = rows(&LaneBuilder::present(&sessions, with.panes));
    let failed = |why: Error| rows.iter().map(|r| (r.key, Err(why.again()))).collect();
    let table = match with.table {
        Ok(t) => t,
        Err(why) => return failed(why.again()),
    };
    if !log_there {
        return failed(Error::Unread("state/queue.log is not there".into()));
    }
    let trees = trees(
        table,
        with.panes,
        &rows.iter().map(|r| r.key).collect::<Vec<_>>(),
    );
    let repo = tools.join("..");
    let w = World {
        state: &state,
        repo: &repo,
        table,
        rows,
        trees,
        sessions: with.sessions,
        held: with.held,
        now: with.now,
    };
    w.rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let own = lines
                .iter()
                .find(|(key, _)| *key == row.key)
                .map_or(&[][..], |(_, l)| l.as_slice());
            (
                row.key,
                one(
                    kept,
                    &w,
                    i,
                    own,
                    with.gate.as_ref(),
                    !with.agy.iter().any(|k| *k == row.stop),
                ),
            )
        })
        .collect()
}

/// Stopped by you: no runner's own stop is an alarm, and one that ended says "off"
pub fn quiet(runners: &mut [(&'static str, Result<Runner, Error>)]) {
    for (_, runner) in runners.iter_mut() {
        if let Ok(r) = runner {
            r.stopped = None;
            if r.state == State::Stopped {
                r.state = State::Off;
            }
        }
    }
}

/// The lines for the header's "N not read": each runner that could not be read, with its reason
pub fn unread(runners: &[(&'static str, Result<Runner, Error>)]) -> Vec<String> {
    runners
        .iter()
        .filter_map(|(key, r)| {
            Some(format!(
                "Runners: {}: {}",
                super::done::name(key),
                r.as_ref().err()?
            ))
        })
        .collect()
}
