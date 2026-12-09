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
use crate::control::worker::{tools_flight, LaneWorker};
use crate::ship::macwait::MacWait;
use crate::Error;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Runner {
    pub running: bool,
    pub state: State,
    pub paused: Option<GatePause>,
    pub stopped: Option<Stopped>,
    pub bugs_wait: u32,
    pub building: Option<Building>,
    pub ship: Option<Ship>,
    #[serde(default)]
    pub mac_held: String,
    #[serde(default)]
    pub wait_for: String,
    #[serde(default)]
    pub release_suite: bool,
}

struct Row {
    key: &'static str,
    tmux: &'static str,
    alive: &'static str,
    idle: Option<&'static str>,
    empty: &'static str,
    n: u32,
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

fn rows(workers: &[LaneWorker]) -> Vec<Row> {
    let mut all: Vec<Row> = ROWS.into();
    all.extend(workers.iter().map(|b| {
        Row {
            key: b.key(),
            tmux: LaneWorker::kept(LaneWorker::tmux(b.row.4, b.n)),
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

pub(crate) fn tmux_of(key: &str) -> Option<&'static str> {
    if let Some(r) = ROWS.iter().find(|r| r.key == key) {
        return Some(r.tmux);
    }
    LaneWorker::of_key(key).map(|b| LaneWorker::kept(LaneWorker::tmux(b.row.4, b.n)))
}

pub fn trees(table: &[Proc], panes: &[(String, String)], keys: &[&str]) -> Vec<HashSet<String>> {
    let tmuxes: Vec<&str> = keys.iter().map(|k| tmux_of(k).unwrap_or("")).collect();
    procs::trees_in(table, panes, &tmuxes)
}

struct World<'a> {
    state: &'a Path,
    repo: &'a Path,
    table: &'a [Proc],
    rows: Vec<Row>,
    trees: Vec<HashSet<String>>,
    sessions: &'a Sessions,
    held: &'a Holds,
    mac: &'a [MacWait],
    now: Timestamp,
}

fn alive(w: &World, i: usize) -> bool {
    let Ok(found) = Regex::new(w.rows[i].alive) else {
        return false;
    };
    let mine = |pid: &str| match i {
        0 => !w.trees[1..].iter().any(|t| t.contains(pid)),
        _ => w.trees[i].contains(pid),
    };
    w.table
        .iter()
        .any(|p| found.is_match(&p.command) && mine(&p.pid))
}

fn tools_builds(kept: &mut Kept, state: &Path) -> bool {
    let Ok(Some(r)) = tools::record(kept, state, &tools_flight(1)) else {
        return false;
    };
    r.by == By::Runner
        && matches!(
            r.stage,
            StageName::Build | StageName::Check | StageName::Merge
        )
}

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
    let (alive, stop_file) = (alive(w, i), w.held.stops.contains_key(row.stop));
    let restarting =
        planned(w.state, row.tmux, w.now.into()) && (!alive || stop_file || row.n >= 2);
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
    let ship = if tools {
        None
    } else {
        ship_of(kept, w, i, lines)?
    };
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
    let noted = gated.then(|| lanes::room_note(lines)).flatten();
    let paused = if asleep {
        Some(gate.cloned().unwrap_or_default())
    } else if let Some(note) = noted.filter(|_| !building_now) {
        Some(note)
    } else {
        gate.cloned().filter(|_| gated && building_now)
    };
    let shipping_now = ship.as_ref().is_some_and(Ship::shipping);
    let idle = match row.idle {
        None => true,
        Some(file) => {
            (!row.empty.is_empty() && last.contains(row.empty))
                || (kept.read(&w.state.join(file)).is_some())
        }
    };
    let wait_for = if alive {
        lanes::lock_wait_for(lines).unwrap_or_default()
    } else {
        String::new()
    };
    let release_suite = alive && lanes::in_release_suite(lines);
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
        State::Building
    } else if paused.is_some() {
        State::Paused
    } else if shipping_now {
        State::Shipping
    } else if !wait_for.is_empty() || release_suite || !idle {
        State::Running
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
        mac_held: if !w.mac.is_empty() && building::holds_open(lines) {
            MacWait::held_words(w.mac)
        } else {
            String::new()
        },
        wait_for,
        release_suite,
    })
}

fn ship_of(kept: &mut Kept, w: &World, i: usize, lines: &[String]) -> Result<Option<Ship>, Error> {
    let none = HashSet::new();
    let others: HashSet<String> = w.trees[1..].iter().flatten().cloned().collect();
    let rel = if i == 0 {
        releasing(w.table, &others, false, &none)
    } else {
        releasing(w.table, &w.trees[i], true, &none)
    };
    let run = procs::ship_run(w.table, &w.trees[i]);
    shipping::read(
        kept,
        w.repo,
        lines,
        rel.as_ref(),
        run.as_ref(),
        w.rows[i].stop != "testfix",
        w.now,
    )
}

impl Runner {
    pub fn held(&self) -> bool {
        !self.mac_held.is_empty()
    }
}

pub struct Inputs<'a> {
    pub table: &'a Result<Vec<Proc>, Error>,
    pub panes: &'a Result<Vec<(String, String)>, Error>,
    pub sessions: &'a Sessions,
    pub held: &'a Holds,
    pub gate: Option<GatePause>,
    pub agy: &'a [String],
    pub mac: &'a [MacWait],
    pub now: Timestamp,
}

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
        DevHome::of(tools).join("state/queue.log").is_file(),
    )
}

pub fn read_when(
    kept: &mut Kept,
    tools: &Path,
    lines: &[(&'static str, Vec<String>)],
    with: &Inputs,
    log_there: bool,
) -> Vec<(&'static str, Result<Runner, Error>)> {
    let state = DevHome::of(tools).join("state");
    let sessions = kept.read(&state.join("sessions.json")).unwrap_or_default();
    let panes_slice = with.panes.as_ref().map_or(&[][..], Vec::as_slice);
    let rows = rows(&LaneWorker::present(&sessions, panes_slice));
    let failed = |why: Error| rows.iter().map(|r| (r.key, Err(why.again()))).collect();
    let table = match with.table {
        Ok(t) => t,
        Err(why) => return failed(why.again()),
    };
    let panes = match with.panes {
        Ok(p) => p,
        Err(why) => return failed(why.again()),
    };
    if !log_there {
        return failed(Error::Unread("state/queue.log is not there".into()));
    }
    let trees = trees(
        table,
        panes,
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
        mac: with.mac,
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
