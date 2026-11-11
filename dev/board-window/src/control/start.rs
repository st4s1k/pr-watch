// The starts, once node's (startAll, startAgain and the `start` and `boot` entries of commands.mjs):
// `start [sha]`, every loop that does not run starts; `boot`, the same at login unless you stopped it all. The tmux commands
// have a node copy until part 7 (runners.rs): change both or neither.
use super::runners::{
    builders_of, runners, start_named, start_runner, start_watchdog, BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, REFACTOR2, RESTART, STOP, TESTFIX, TESTS, TOOLS,
};
use super::holds::{set_text, Kind};
use super::{lines, World};
use crate::cmds::told::Told;

/// The board's Stop: its file in state/
pub(crate) const STOPPED: &str = "STOPPED";
/// Start waits this many seconds for an end that runs
const ENDING: u32 = 60;
/// The marks the state files carry once they are named by the lane ids and the Refactor lane
const MARKS: [&str; 2] = [".lane-ids", ".lane-refactor"];

/// start [sha]: the stop of the board ends first, then every loop that does not run starts; with a sha the feature runner tests
/// and ships that built commit first
pub(crate) fn start(w: &World, first: &str) -> Told {
    if w.there(STOPPED) {
        start_again(w); // the dev board's Start: the stop is over
    }
    take_marks(w);
    start_all(w, first)
}

/// boot (at login): start, unless you stopped it all (the board's Stop)
pub(crate) fn boot(w: &World) -> Told {
    if w.there(STOPPED) {
        return lines(&["stopped by you: nothing started (Start starts it all)".to_string()]);
    }
    take_marks(w);
    start_all(w, "")
}

/// Each mark that is not there yet is written, as a time (the moves of 2026-10-27 and 2026-11-08 are over: no file is moved)
fn take_marks(w: &World) {
    let _ = std::fs::create_dir_all(w.dir());
    for mark in MARKS.iter().filter(|m| !w.there(m)) {
        let _ = std::fs::write(w.state(mark), format!("{}\n", w.stamp()));
    }
}

/// Start: the stop ends. An end that runs finishes first (up to a minute); then STOPPED and the stops of the runners go; every
/// Pause stays (the header's and each runner's own: only Resume ends it, 2026-10-20: a bug runner paused at night would have
/// gone on after a Stop and Start); start starts the rest, and each interrupted item is built again from scratch
fn start_again(w: &World) {
    for _ in 0..ENDING {
        let stopped = w.read(STOPPED);
        if !stopped.lines().any(|l| l == "ending") || stopped.lines().any(|l| l.starts_with("ended ")) {
            break;
        }
        (w.sleep)(1);
    }
    w.tmux.kill(STOP);
    w.remove(STOPPED);
    for (_, id) in runners() {
        set_text(&w.dir(), Kind::Stopped, id, "");
    }
    w.say("stop: Start pressed: everything starts again");
}

/// Every loop that does not run starts: the watchdog, the health, errors and tests loops, each runner; the feature runner last
fn start_all(w: &World, first: &str) -> Told {
    start_watchdog(w);
    for name in [HEALTH, ERRORS, TESTS] {
        start_named(w, name);
    }
    for name in [BUGS, TESTFIX, TOOLS, REFACTOR] {
        start_runner(w, name, "");
    }
    if builders_of(&w.read("sessions.json")) == 2 {
        start_runner(w, REFACTOR2, "");
    }
    if !start_runner(w, QUEUE, first) {
        return lines(&[format!("already running: tmux attach -t {QUEUE}")]);
    }
    if !w.tmux.has(RESTART) {
        w.remove(".restarting"); // a restart that waits keeps its mark
    }
    lines(&[format!("started: tmux attach -t {QUEUE} (log: {})", w.state("queue.log").display())])
}
