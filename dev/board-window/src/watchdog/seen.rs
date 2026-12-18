use super::clock::Clock;
use super::health::Health;
use super::lane::Lane;
use super::releases::Releases;
use super::sessions::Sessions;
use super::sleep::Sleep;
use super::state::WatchState;
use crate::control::worker::LaneWorker;
use crate::reader::hang::Note;
use crate::reader::procs::Proc;
use crate::standing::Standing;
use jiff::Timestamp;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

const HELD_FILE: &str = ".watchdog-held";
const PIDS_FILE: &str = ".watchdog-pids";
const NET_FILE: &str = ".watchdog-net";
const FRESH: i64 = 300;

pub struct Seen {
    pub log: Vec<String>,
    pub own: Vec<(&'static str, Vec<String>)>,
    pub table: Vec<Proc>,
    pub panes: Vec<(String, String)>,
    pub held: bool,
    pub now: Timestamp,
    pub pid: String,
    pub train_pid: String,
    pub lock: String,
    pub cargo: Vec<String>,
    pub asleep: Vec<Note>,
    pub yields: bool,
    pub held_at: Option<Timestamp>,
    pub net_down: bool,
    pub net_at: Option<Timestamp>,
    pub first_seen: HashMap<String, i64>,
    pub standings: BTreeMap<String, Standing>,
}

impl Seen {
    pub(crate) fn now(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        releases: &dyn Releases,
        health: &dyn Health,
    ) -> Seen {
        let (log, table) = (state.lines(), health.table());
        let pid = state.read(".ship.lock/pid").trim().to_string();
        let train_pid = state.read(".train.lock/pid").trim().to_string();
        let holder =
            table
                .iter()
                .find(|p| p.pid == pid)
                .map_or("a process that is gone".to_string(), |p| {
                    p.command
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(160)
                        .collect()
                });
        let note = state.read(".ship.lock/for").trim().to_string();
        let seconds = clock.seconds();
        let held = releases.held();
        if held {
            state.write(HELD_FILE, &format!("{seconds}\n"));
        }
        let held_at = state
            .read(HELD_FILE)
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|at| *at != 0)
            .and_then(|at| Timestamp::from_second(at).ok());
        let lock = if pid.is_empty() {
            String::new()
        } else {
            format!(
                "{pid} · {holder}{}",
                if note.is_empty() {
                    String::new()
                } else {
                    format!(" ({note})")
                }
            )
        };
        let (net_down, net_at) = Seen::net(state, seconds);
        let pids: Vec<String> = table.iter().map(|p| p.pid.clone()).collect();
        let panes = sessions.panes();
        let standings = Seen::read_standings(state, &panes);
        Seen {
            own: Lane::lines_by_key(&log),
            log,
            panes,
            held,
            now: Timestamp::from_second(seconds).unwrap_or_default(),
            lock,
            cargo: health.cargo_lock(),
            first_seen: Seen::first_seen(clock, state, &pids),
            asleep: Sleep::note(clock, state, health),
            yields: health.yields(),
            held_at,
            net_down,
            net_at,
            table,
            pid,
            train_pid,
            standings,
        }
    }

    fn read_standings(
        state: &dyn WatchState,
        panes: &[(String, String)],
    ) -> BTreeMap<String, Standing> {
        let mut standings = BTreeMap::new();
        let sessions_json = state.read("sessions.json");
        let mut read = |name: &str| state.read(name);
        for lane in Lane::all() {
            crate::standing::load_worker_standings(&mut standings, lane.key, &mut read);
        }
        for worker in LaneWorker::present(&sessions_json, panes) {
            crate::standing::load_worker_standings(&mut standings, worker.key(), &mut read);
        }
        standings
    }

    fn net(state: &dyn WatchState, now: i64) -> (bool, Option<Timestamp>) {
        let health: serde_json::Value =
            serde_json::from_str(&state.read("health.json")).unwrap_or_default();
        let fresh = health["at"]
            .as_str()
            .and_then(crate::reader::holds::iso)
            .is_some_and(|at| now - at.as_second() < FRESH);
        let down = fresh
            && health["failing"].as_array().is_some_and(|f| !f.is_empty())
            && health["green"] != true;
        if down {
            state.write(NET_FILE, &format!("{now}\n"));
        }
        let at = state
            .read(NET_FILE)
            .trim()
            .parse::<i64>()
            .ok()
            .and_then(|at| Timestamp::from_second(at).ok());
        (down, at)
    }

    pub fn first_seen(
        clock: &dyn Clock,
        state: &dyn WatchState,
        pids: &[String],
    ) -> HashMap<String, i64> {
        let text = state.read(PIDS_FILE);
        let old: HashMap<&str, i64> = text
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter_map(|(pid, at)| Some((pid, at.parse().ok()?)))
            .collect();
        let first = if old.is_empty() { 0 } else { clock.seconds() };
        let now: BTreeMap<&String, i64> = pids
            .iter()
            .map(|pid| (pid, old.get(pid.as_str()).copied().unwrap_or(first)))
            .collect();
        state.write(
            PIDS_FILE,
            &now.iter().fold(String::new(), |mut out, (pid, at)| {
                let _ = writeln!(out, "{pid} {at}");
                out
            }),
        );
        now.into_iter().map(|(pid, at)| (pid.clone(), at)).collect()
    }
}
