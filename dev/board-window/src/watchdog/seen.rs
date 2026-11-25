// What the watchdog sees at one look: queue.log and each lane's lines, the processes, the waits, the ship lock's holder, the
// Mac's sleep, and when each process was first seen (state/.watchdog-pids).
use super::lane::Lane;
use super::sleep::Sleep;
use super::WatchWorld;
use crate::reader::hang::Note;
use crate::reader::procs::Proc;
use jiff::Timestamp;
use std::collections::{BTreeMap, HashMap};

const HELD_FILE: &str = ".watchdog-held"; // seconds since 1970 of the last look that saw the sessions held
const PIDS_FILE: &str = ".watchdog-pids";

/// What is seen of every lane at one look: queue.log and each lane's lines, the processes and the tmux panes, whether the
/// sessions are held, the ship lock's pid and what holds it, the cargo slots' pids, the Mac's sleep, whether the runners
/// yield to a ticket session that waits for the Mac, when the sessions were last seen held, when each process was first seen
pub struct Seen {
    pub log: Vec<String>,
    pub own: Vec<(&'static str, Vec<String>)>,
    pub table: Vec<Proc>,
    pub panes: Vec<(String, String)>,
    pub held: bool,
    pub now: Timestamp,
    pub pid: String,
    pub lock: String,
    pub cargo: Vec<String>,
    pub asleep: Vec<Note>,
    pub yields: bool,
    pub held_at: Option<Timestamp>,
    pub first_seen: HashMap<String, i64>,
}

impl Seen {
    /// What the watchdog sees now: queue.log and each lane's lines, the processes, the waits, the ship lock's holder, the Mac's sleep
    pub(crate) fn now(w: &mut dyn WatchWorld) -> Seen {
        let (log, table) = (w.lines(), w.table());
        let pid = w.read(".ship.lock/pid").trim().to_string();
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
        let note = w.read(".ship.lock/for").trim().to_string(); // who and what for: "the bug runner: release v1.154.3"
        let seconds = w.seconds();
        let held = w.held();
        if held {
            w.write(HELD_FILE, &format!("{seconds}\n")); // when the hold ends, the sessions' quiet time starts
        }
        let held_at = w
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
        let pids: Vec<String> = table.iter().map(|p| p.pid.clone()).collect();
        Seen {
            own: Lane::lines_by_key(&log),
            log,
            panes: w.panes(),
            held,
            now: Timestamp::from_second(seconds).unwrap_or_default(),
            lock,
            cargo: w.cargo_lock(),
            first_seen: Seen::first_seen(w, &pids),
            asleep: Sleep::note(w),
            yields: w.yields(), // a hold is no hang
            held_at,
            table,
            pid,
        }
    }

    /// When each process was first seen, kept in state/.watchdog-pids ("<pid> <seconds>"). With no earlier look all are old (0),
    /// none new
    pub fn first_seen(w: &mut dyn WatchWorld, pids: &[String]) -> HashMap<String, i64> {
        let text = w.read(PIDS_FILE);
        let old: HashMap<&str, i64> = text
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter_map(|(pid, at)| Some((pid, at.parse().ok()?)))
            .collect();
        let first = if old.is_empty() { 0 } else { w.seconds() };
        let now: BTreeMap<&String, i64> = pids
            .iter()
            .map(|pid| (pid, old.get(pid.as_str()).copied().unwrap_or(first)))
            .collect();
        w.write(
            PIDS_FILE,
            &now.iter()
                .map(|(pid, at)| format!("{pid} {at}\n"))
                .collect::<String>(),
        );
        now.into_iter().map(|(pid, at)| (pid.clone(), at)).collect()
    }
}
