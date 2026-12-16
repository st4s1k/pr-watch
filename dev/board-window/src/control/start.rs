use super::holds::{Holds, Kind};
use super::runners::{
    LoopSessions, BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, RESTART, STOP, TESTFIX, TESTS, TOOLS,
};
use super::worker::LaneWorker;
use super::{attach_hint, lines, World};
use crate::cmds::told::Told;
use crate::reader::doctors::{LANES, RUNNERS};

pub(crate) const STOPPED: &str = "STOPPED";
const ENDING: u32 = 60;
const MARKS: [&str; 2] = [".lane-ids", ".lane-refactor"];

pub(crate) struct Starts<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Starts<'_> {
    pub(crate) fn start(&self, first: &str) -> Told {
        let moved = self.w.there(STOPPED) && self.start_again();
        self.take_marks();
        self.w.drain_legacy_tmux();
        let told = self.start_all(first);
        if moved {
            self.w.ends.tray_again();
        }
        told
    }

    pub(crate) fn boot(&self) -> Told {
        if self.w.there(STOPPED) {
            return lines(&["stopped by you: nothing started (Start starts it all)".to_string()]);
        }
        self.take_marks();
        self.w.drain_legacy_tmux();
        self.start_all("")
    }

    fn take_marks(&self) {
        let w = self.w;
        let _ = std::fs::create_dir_all(w.dir());
        for mark in MARKS.iter().filter(|m| !w.there(m)) {
            let _ = std::fs::write(w.state(mark), format!("{}\n", w.stamp()));
        }
    }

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
                for line in &lines {
                    w.say(line);
                }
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
        for n in 2..=LaneWorker::workers_of(&w.read("sessions.json"), "app") {
            loops.start_runner(&LaneWorker::tmux(QUEUE, n), "");
        }
        if !loops.start_runner(QUEUE, first) {
            return lines(&[format!("already running: {}", attach_hint(QUEUE))]);
        }
        if !w.tmux.has(RESTART) {
            w.remove(".restarting");
        }
        lines(&[format!(
            "started: {} (log: {})",
            attach_hint(QUEUE),
            w.state("queue.log").display()
        )])
    }
}
