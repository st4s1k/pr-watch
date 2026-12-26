use super::holds::{Holds, Kind};
use super::runners::{
    LoopSessions, BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, RESTART, STOP, TESTFIX, TESTS, TOOLS,
};
use super::worker::LaneWorker;
use super::{attach_hint, lines, World};
use crate::cmds::told::Told;
use crate::reader::doctors::{LANES, RUNNERS};
use serde_json::Value;

pub(crate) const STOPPED: &str = "STOPPED";
const ENDING: u32 = 60;

pub(crate) struct Starts<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Starts<'_> {
    pub(crate) fn start(&self, first: &str) -> Told {
        if !first.is_empty() && !crate::ship::valid_sha(first) {
            return Told::failed(2, format!("invalid sha: {first}"));
        }
        let _ = std::fs::create_dir_all(self.w.dir());
        let note = self.w.there(STOPPED).then(|| self.start_again()).flatten();
        let mut told = self.start_all(first);
        if let Some(note) = note {
            told.out.push_str(&note);
            told.out.push('\n');
        }
        told
    }

    pub(crate) fn boot(&self) -> Told {
        if self.w.there(STOPPED) {
            return lines(&["stopped by you: nothing started (Start starts it all)".to_string()]);
        }
        let _ = std::fs::create_dir_all(self.w.dir());
        self.start_all("")
    }

    fn start_again(&self) -> Option<String> {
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
        w.host.kill(STOP);
        w.remove(STOPPED);
        let ids: Vec<&str> = LANES.iter().take(RUNNERS).map(|l| l.0).collect();
        let note = Holds::set_many(&w.dir(), Kind::Stopped, &ids, &Value::Null)
            .err()
            .map(|why| format!("the stops in state/holds.json could not be taken back: {why}"));
        if let Some(note) = &note {
            w.say(note);
        }
        w.say("stop: Start pressed: everything starts again");
        note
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
        if !w.host.has(RESTART) {
            w.remove(".restarting");
        }
        lines(&[format!(
            "started: {} (log: {})",
            attach_hint(QUEUE),
            w.state("queue.log").display()
        )])
    }
}
