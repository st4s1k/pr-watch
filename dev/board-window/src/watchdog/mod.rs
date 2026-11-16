// The watchdog (`prw-dev run watch`, tmux pr-watch-watchdog): every lane (the runners, the tests job, the errors loop, the
// health loop) and every kind of trouble gets a doctor session (doctor.rs; at most 3 in 12 h per lane, no usage gate): a stop
// that is not the maintainer's; a release that failed, fixed and cut again; a stage or session stuck (look.rs), its hung
// process ended by the doctor, else the lane restarted (a build being shipped ships first: nothing is lost). A lane gone with
// no word of its own starts again. The maintainer, 2026-10-08: "I want to be out of the loop if possible ... fixing is your
// responsibility, or rather orchestrators responisiblity, the main runner", then "too narrow of a rule" on one that only
// unstuck runners. It starts again by itself on a new build of the program. After the devboard's Stop nothing starts again;
// a runner or the tests job paused by you gets no doctor until Resume. It also reads PR Watch's moves through prw every 10 min
// and tells the dev chat what flowed wrong (flowlook.rs) and each new health problem (healthlook.rs), and starts the daily jobs (daily.rs).
// Pure: the world comes in as a WatchWorld, the real one in world.rs. Twin of runner/ts/watchdog.ts, which is gone;
// tests/watchlook.rs.
pub mod cmd;
pub mod daily;
pub mod doctor;
pub mod flow;
pub mod flowlook;
pub mod healthlook;
pub mod lanes;
pub mod look;
pub mod sleep;
pub mod trouble;
pub mod world;

use crate::control::holds::{Holds, Stop, ALL};
use crate::control::id_of;
use crate::Error;
use crate::loops::cmd::LoopCmd;
use crate::reader::procs::Proc;
use crate::session::End;
use jiff::Timestamp;
use lanes::{builders, lane_lines, lanes, left_to_you, lines_of, Lane, HAND};
use look::{look_of, Look, Seen};
use serde_json::Value;
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub const LOOK: u64 = 60; // seconds between two looks
const UP: &str = ".watchdog-up"; // the lanes' tmux sessions it saw running at its last look
const HELD_FILE: &str = ".watchdog-held"; // seconds since 1970 of the last look that saw the sessions held

/// What the watchdog needs of the world. A file name is one in state/
pub trait WatchWorld {
    /// The tools root
    fn tools(&self) -> String;
    /// state/<name>'s text, "" when none
    fn read(&mut self, name: &str) -> String;
    fn write(&mut self, name: &str, text: &str);
    fn there(&mut self, name: &str) -> bool;
    /// That lane's mark (state/lane-<lane>.json), "" when none
    fn lane_mark(&mut self, key: &str, kind: &str) -> String;
    /// The mark kept, a newline after it
    fn set_lane_mark(&mut self, key: &str, kind: &str, text: &str);
    /// A queue.log line
    fn say(&mut self, line: &str);
    /// queue.log's lines, the kept past days first
    fn lines(&mut self) -> Vec<String>;
    /// Now, in seconds since 1970
    fn seconds(&mut self) -> i64;
    /// The wait between two looks
    fn sleep(&mut self, seconds: u64);
    /// Sleeps; Stop ends it early
    fn nap(&mut self, seconds: u64);
    /// The devboard's Stop
    fn stopped(&mut self) -> bool;
    /// One Claude session in the clone
    fn session(&mut self, task: &str, label: &str) -> End;
    /// That tmux session runs
    fn has(&mut self, name: &str) -> bool;
    /// A tmux session started with that command
    fn start(&mut self, name: &str, command: &str);
    fn kill(&mut self, name: &str);
    /// A runner started in its tmux session, `first` the built commit it ships first
    fn start_runner(&mut self, name: &str, first: &str);
    /// A loop started in its tmux session (the tests job, the errors loop, the health loop)
    fn start_loop(&mut self, name: &str);
    /// The holds (state/holds.json)
    fn holds(&mut self) -> Holds;
    /// That lane's stop after its item kept as it was
    fn keep_stop(&mut self, id: &str, stop: &Stop);
    /// A process whose command line matches runs (pgrep -f)
    fn running(&mut self, pattern: &str) -> bool;
    /// That process ended
    fn end(&mut self, pid: &str);
    /// When the newest release tag was cut, seconds since 1970; 0 when none
    fn tag_at(&mut self) -> i64;
    /// That release is tagged on origin
    fn tagged(&mut self, version: &str) -> bool;
    /// main has app changes and an Unreleased section after the newest tag
    fn unreleased(&mut self) -> bool;
    /// Every process (ps)
    fn table(&mut self) -> Vec<Proc>;
    /// Every tmux pane: its session's name and its pid
    fn panes(&mut self) -> Vec<(String, String)>;
    /// No Claude session starts: a Pause, the health check red
    fn held(&mut self) -> bool;
    /// A ticket session waits for the Mac: the runners hold
    fn yields(&mut self) -> bool;
    /// The pid that holds the cargo tests lock, "" when none
    fn cargo_lock(&mut self) -> String;
    /// A runner session's steps, as live writes them (<answer>.live)
    fn steps(&mut self, answer: &str) -> String;
    /// When a file was last written to, ms since 1970; a star in its name: the newest that fits
    fn mtime(&mut self, path: &str) -> Option<i64>;
    /// Seconds the Mac's clocks slept since it started; none: not read
    fn asleep(&mut self) -> Option<i64>;
    /// Seconds since 1970 of the newest Claude transcript write; none: not read
    fn claude_at(&mut self) -> Option<f64>;
    /// The Mac is in dark wake now: no screen, slow
    fn dark(&mut self) -> bool;
    /// The watchdog's code as one stamp: it changes with a new build
    fn code(&mut self) -> String;
    /// The watchdog started again on the new program, in its own pane
    fn again(&mut self);
    /// PR Watch's checks are Manual (check_interval 0)
    fn manual_checks(&mut self) -> bool;
    /// What `prw tables --json` gave, or why it gave none
    fn tables(&mut self) -> Result<Value, Error>;
    /// What `prw state moves --since <since> --json` gave
    fn moves(&mut self, since: &str) -> Result<Value, Error>;
    /// `prw-dev run health`'s problems, found in this process
    fn dev_problems(&mut self) -> Vec<crate::control::health::Problem>;
    /// What `prw health --json` gave (exit 1, not green, is a read), or why it gave none
    fn app_health(&mut self) -> Result<Value, Error>;
    /// Words for the dev chat: why it was not reached, none when it was
    fn tell(&mut self, text: &str) -> Option<String>;
    /// What `groom-check tick` printed
    fn groom_tick(&mut self) -> String;
    /// The build files' net: any target/ not in use deleted when the disk is short
    fn target_net(&mut self);
    /// Ends the processes with no parent in the work folders, and says so once
    fn orphan_net(&mut self);
    /// Seconds since the last docs sweep began; none: never
    fn swept_ago(&mut self) -> Option<u64>;
}

/// Where to look on in `lines`: just after the saved line, found by its words, so a change to how the lanes are split moves
/// nothing. Nothing saved is 0; a line no longer there is the end; a count saved by an older watchdog is a count
pub(crate) fn seen(w: &mut dyn WatchWorld, l: &Lane, lines: &[String]) -> usize {
    let mark = w.lane_mark(l.key, "seen");
    let saved = mark.strip_suffix('\n').unwrap_or(&mark);
    if saved.bytes().all(|b| b.is_ascii_digit()) {
        return saved.parse().unwrap_or(0);
    }
    lines.iter().rposition(|line| line == saved).map_or(lines.len(), |at| at + 1)
}

/// Handled up to `upto` lines: the last of them is saved (its time and words)
pub(crate) fn mark(w: &mut dyn WatchWorld, l: &Lane, lines: &[String], upto: usize) {
    let last = upto.checked_sub(1).and_then(|at| lines.get(at)).map_or("0", String::as_str);
    w.set_lane_mark(l.key, "seen", last);
}

/// What the watchdog sees now: queue.log and each lane's lines, the processes, the waits, the ship lock's holder, the Mac's sleep
pub(crate) fn see_now(w: &mut dyn WatchWorld) -> Seen {
    let (log, table) = (w.lines(), w.table());
    let pid = w.read(".ship.lock/pid").trim().to_string();
    let holder = table.iter().find(|p| p.pid == pid).map_or("a process that is gone".to_string(), |p| p.command.lines().next().unwrap_or("").chars().take(160).collect());
    let note = w.read(".ship.lock/for").trim().to_string(); // who and what for: "the bug runner: release v1.154.3"
    let seconds = w.seconds();
    let held = w.held();
    if held {
        w.write(HELD_FILE, &format!("{seconds}\n")); // when the hold ends, the sessions' quiet time starts
    }
    let held_at = w.read(HELD_FILE).trim().parse::<i64>().ok().filter(|at| *at != 0).and_then(|at| Timestamp::from_second(at).ok());
    let lock = if pid.is_empty() { String::new() } else { format!("{pid} · {holder}{}", if note.is_empty() { String::new() } else { format!(" ({note})") }) };
    let pids: Vec<String> = table.iter().map(|p| p.pid.clone()).collect();
    Seen {
        own: lane_lines(&log),
        log,
        panes: w.panes(),
        held,
        now: Timestamp::from_second(seconds).unwrap_or_default(),
        lock,
        cargo: w.cargo_lock(),
        first_seen: sleep::see_pids(w, &pids),
        asleep: sleep::note_sleep(w),
        yields: w.yields(), // a hold is no hang
        held_at,
        table,
        pid,
    }
}

/// What it sees of one lane: its lines, its processes, its sessions' steps, the locks
pub(crate) fn look_at<'a>(w: &mut dyn WatchWorld, l: &Lane, s: &'a Seen) -> Look<'a> {
    let world = RefCell::new(w);
    look_of(l, s, &mut |answer| world.borrow_mut().steps(answer), &mut |path| world.borrow_mut().mtime(path))
}

/// Every lane a look takes: the fixed ones, then the build lanes' builders 2 up (and any over the count still running)
fn watched(w: &mut dyn WatchWorld, panes: &[(String, String)]) -> Vec<Lane> {
    let mut all = lanes();
    let sessions = w.read("sessions.json");
    all.extend(builders(&sessions, panes));
    all
}

/// A runner paused by you: the header's Pause or its own; the tests job by its own
fn paused_by_you(w: &mut dyn WatchWorld, l: &Lane) -> bool {
    let paused = w.holds().paused;
    left_to_you(l, paused.contains_key(ALL), l.pause.is_some_and(|lane| paused.contains_key(&id_of(lane))))
}

/// One look at every lane, at most one doctor in it: true when it acted (the next look sees the world after it). The lanes it
/// saw running are kept in state/.watchdog-up, so one gone since is seen after its own restart too
pub fn look_once(w: &mut dyn WatchWorld) -> bool {
    let now = see_now(w);
    let mut up: Vec<String> = w.read(UP).lines().filter(|name| !name.is_empty()).map(String::from).collect();
    for l in watched(w, &now.panes) {
        if w.stopped() {
            return false;
        }
        // a planned restart starts it itself; paused by you: no doctor until Resume (a builder over the count is watched only while it runs)
        if w.there(&format!(".restart-{}", l.tmux)) || paused_by_you(w, &l) {
            continue;
        }
        let k = look_at(w, &l, &now);
        let running = w.has(l.tmux);
        if !running && l.runner && w.running(HAND) {
            continue; // a push, a fix or a park by hand: after it
        }
        let was_up = up.iter().any(|name| name == l.tmux);
        up.retain(|name| name != l.tmux || running);
        if running && !was_up {
            up.push(l.tmux.to_string());
        }
        w.write(UP, &up.iter().map(|name| format!("{name}\n")).collect::<String>());
        let acted = (l.runner && l.key != "tools" && trouble::release(w, &l, &k)) || (!running && trouble::down(w, &l, &k, was_up)) || (running && trouble::stuck(w, &l, &k));
        if acted {
            return true;
        }
    }
    false
}

/// What went wrong before it first started is settled by whoever started it: each lane's mark is its last line now. A count
/// saved before is made a line, once
pub fn first_marks(w: &mut dyn WatchWorld) {
    let log = lane_lines(&w.lines());
    let panes = w.panes();
    for l in watched(w, &panes) {
        let mine = lines_of(&log, l.key);
        let saved = w.lane_mark(l.key, "seen");
        let body = saved.strip_suffix('\n').unwrap_or(&saved);
        if saved.is_empty() || (!body.is_empty() && body.bytes().all(|b| b.is_ascii_digit())) {
            let upto = if saved.is_empty() { mine.len() } else { seen(w, &l, mine) };
            mark(w, &l, mine, upto);
        }
    }
}

/// One look of the loop that must never end the watchdog: its failing is one line
fn guarded(w: &mut dyn WatchWorld, what: &str, look: impl FnOnce(&mut dyn WatchWorld)) {
    if let Err(panic) = catch_unwind(AssertUnwindSafe(|| look(&mut *w))) {
        w.say(&format!("watchdog: {what} failed ({})", LoopCmd::panic_line(panic.as_ref())));
    }
}

/// `prw-dev run watch`: until the devboard's Stop, or until its code changed (it starts again on the new program)
pub fn watch(w: &mut dyn WatchWorld) {
    let code = w.code();
    first_marks(w);
    loop {
        w.sleep(LOOK);
        if w.stopped() {
            return; // the devboard's Stop: nothing is started again
        }
        if w.code() != code {
            w.say("watchdog: its code changed: it starts again on the new files");
            return w.again();
        }
        look_once(w);
        guarded(w, "cut or flow look", |w| {
            daily::cut_left(w);
            flowlook::flow_look(w); // PR Watch's flow, at most once per 10 min
        });
        guarded(w, "health look", healthlook::health_look); // the dev and app health, at most once per 10 min
        guarded(w, "systems look", |w| {
            daily::systems_due(w); // the three systems' run at its When time, in a session of its own
            daily::finder_due(w); // the Refactor lane's finder pass, once a day
        });
        guarded(w, "groom look", daily::groom_look); // the queue groom's code check, and its model sweep when due
        guarded(w, "docs look", |w| {
            daily::docs_look(w);
        }); // the docs sweep at its When time, in its own tmux session
        guarded(w, "orphan net", |w| w.orphan_net()); // a session's busy loops that its own sweep missed
        guarded(w, "target net", |w| w.target_net()); // the build files' net, at most hourly while the disk has room
    }
}
