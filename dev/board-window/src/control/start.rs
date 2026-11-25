// The starts, once node's (startAll, startAgain and its `start` and `boot` commands):
// `start [sha]`, every loop that does not run starts; `boot`, the same at login unless you stopped it all. The tmux commands
// are runners.rs's.
use super::builder::LaneBuilder;
use super::holds::{Holds, Kind};
use super::runners::{
    LoopSessions, BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, RESTART, STOP, TESTFIX, TESTS, TOOLS,
};
use super::{lines, World};
use crate::cmds::told::Told;
use crate::reader::doctors::{LANES, RUNNERS};

/// The board's Stop: its file in state/
pub(crate) const STOPPED: &str = "STOPPED";
/// Start waits this many seconds for an end that runs
const ENDING: u32 = 60;
/// The marks the state files carry once they are named by the lane ids and the Refactor lane
const MARKS: [&str; 2] = [".lane-ids", ".lane-refactor"];

/// The starts in one world
pub(crate) struct Starts<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Starts<'_> {
    /// start [sha]: the stop of the board ends first, then every loop that does not run starts; with a sha the feature runner tests
    /// and ships that built commit first
    pub(crate) fn start(&self, first: &str) -> Told {
        let moved = self.w.there(STOPPED) && self.start_again();
        self.take_marks();
        let told = self.start_all(first);
        if moved {
            self.w.ends.tray_again();
        }
        told
    }

    /// boot (at login): start, unless you stopped it all (the board's Stop)
    pub(crate) fn boot(&self) -> Told {
        if self.w.there(STOPPED) {
            return lines(&["stopped by you: nothing started (Start starts it all)".to_string()]);
        }
        self.take_marks();
        self.start_all("")
    }

    /// Each mark that is not there yet is written, as a time (the moves of 2026-10-27 and 2026-11-08 are over: no file is moved)
    fn take_marks(&self) {
        let w = self.w;
        let _ = std::fs::create_dir_all(w.dir());
        for mark in MARKS.iter().filter(|m| !w.there(m)) {
            let _ = std::fs::write(w.state(mark), format!("{}\n", w.stamp()));
        }
    }

    /// Start: the stop ends. An end that runs finishes first (up to a minute); then STOPPED and the stops of the runners go; every
    /// Pause stays (the header's and each runner's own: only Resume ends it, 2026-10-20: a bug runner paused at night would have
    /// gone on after a Stop and Start); start starts the rest, and each interrupted item is built again from scratch
    fn start_again(&self) -> bool {
        let w = self.w;
        for _ in 0..ENDING {
            let stopped = w.read(STOPPED);
            if !stopped.lines().any(|l| l == "ending")
                || stopped.lines().any(|l| l.starts_with("ended "))
            {
                break;
            }
            (w.sleep)(1);
        }
        w.tmux.kill(STOP);
        let moved = match w.ends.move_home() {
            Ok(lines) => {
                lines.iter().for_each(|line| w.say(line));
                !lines.is_empty()
            }
            Err(why) => {
                w.say(&format!(
                    "stop: the local files did not move to ~/.pr-watch-dev: {why}"
                ));
                false
            }
        };
        w.remove(STOPPED);
        for id in LANES.iter().take(RUNNERS).map(|l| l.0) {
            Holds::set_text(&w.dir(), Kind::Stopped, id, "");
        }
        w.say("stop: Start pressed: everything starts again");
        moved
    }

    /// Every loop that does not run starts: the watchdog, the health, errors and tests loops, each builder; the feature runner last
    fn start_all(&self, first: &str) -> Told {
        let w = self.w;
        let loops = LoopSessions { w };
        loops.start_watchdog();
        for name in [HEALTH, ERRORS, TESTS] {
            loops.start_named(name);
        }
        for name in [BUGS, TESTFIX, TOOLS, REFACTOR] {
            loops.start_lane(name, "");
        }
        for n in 2..=LaneBuilder::builders_of(&w.read("sessions.json"), "app") {
            loops.start_runner(&LaneBuilder::tmux(QUEUE, n), ""); // the feature runner's other builders, before it
        }
        if !loops.start_runner(QUEUE, first) {
            return lines(&[format!("already running: tmux attach -t {QUEUE}")]);
        }
        if !w.tmux.has(RESTART) {
            w.remove(".restarting"); // a restart that waits keeps its mark
        }
        lines(&[format!(
            "started: tmux attach -t {QUEUE} (log: {})",
            w.state("queue.log").display()
        )])
    }
}
