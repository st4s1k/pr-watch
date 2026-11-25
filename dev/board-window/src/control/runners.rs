// Which tmux session runs which loop, each started once; the runners stopped after their items; a loop switched off (they were
// runner/ts/control.ts's runnerCommand, startRunner, startOne, startTests, stopAfter and turnOff). The tmux commands and the
// runners' table live here alone: the watchdog reads them too (watchdog/world.rs).
use super::builder::{LaneBuilder, BUILD_LANES};
use super::holds::{Holds, Kind, OFF_WHY, WATCHDOG_KEY};
use super::{lines, tag_of, World};
use crate::cmds::files::update_record;
use crate::cmds::told::Told;
use crate::program::Program;
use crate::reader::doctors::LANES;
use serde_json::json;
use std::path::Path;

pub(crate) const QUEUE: &str = "pr-watch-queue";
pub(crate) const REFACTOR: &str = "pr-watch-refactor";
pub(crate) const TOOLS: &str = "pr-watch-tools-runner";
pub(crate) const TESTS: &str = "pr-watch-tests";
pub(crate) const BUGS: &str = "pr-watch-bugs";
pub(crate) const TESTFIX: &str = "pr-watch-testfix";
pub(crate) const HEALTH: &str = "pr-watch-health";
pub(crate) const ERRORS: &str = "pr-watch-errors";
pub(crate) const RESTART: &str = "pr-watch-restart";
pub(crate) const STOP: &str = "pr-watch-stop";
pub(crate) const WATCHDOG: &str = "pr-watch-watchdog";
/// state/.restart-<tmux session>: that runner restarts
pub(crate) const MARK: &str = ".restart-";
// No idle sleep while it works (the lid still sleeps); nice: the Mac's own apps come first. No utility QoS clamp (2026-10-06):
// on this M1 Pro it held the tests mostly to the 2 efficiency cores, and the full suite took 44 min
const NICE: &str = "nice -n 10 caffeinate -i";

/// What each Start and Stop switch does: its runner's tmux session and the words it says
const STARTS: [(&str, &str, &str); 5] = [
    ("start-queue", QUEUE, "the runner runs"),
    ("start-bugs", BUGS, "the bug runner runs"),
    ("start-testfix", TESTFIX, "the tests runner runs"),
    ("start-tools", TOOLS, "the tools runner runs"),
    ("start-refactor", REFACTOR, "the Refactor runner runs"),
];
const STOPS: [(&str, &str, &str); 4] = [
    (
        "stop-bugs",
        BUGS,
        "the bug runner stops after the item it runs now",
    ),
    (
        "stop-testfix",
        TESTFIX,
        "the tests runner stops after the item it runs now",
    ),
    (
        "stop-tools",
        TOOLS,
        "the tools runner stops after the item it runs now",
    ),
    (
        "stop-refactor",
        REFACTOR,
        "the Refactor runner stops after the item it runs now",
    ),
];
const OFFS: [(&str, &str, &str); 3] = [
    ("stop-tests", TESTS, "the tests job"),
    ("stop-errors", ERRORS, "the errors loop"),
    ("unwatch", WATCHDOG, "the watchdog"),
];

/// The tmux sessions of the loops in one world: which run, which start, which end
pub(crate) struct LoopSessions<'a> {
    pub(crate) w: &'a World<'a>,
}

impl LoopSessions<'_> {
    /// Every builder that runs, by its tmux session and its lane id (the runners and the extra builders of the build lanes)
    pub(crate) fn running(&self) -> Vec<(String, &'static str)> {
        self.w
            .tmux
            .list()
            .into_iter()
            .filter_map(|name| LaneBuilder::of_tmux(&name).map(|b| (name, b.row.0)))
            .collect()
    }

    /// A loop's key in the waits: its lane id, else the watchdog's
    pub(crate) fn key_of(tmux: &str) -> &'static str {
        let row = LaneBuilder::of_tmux(tmux).map(|b| b.row.0);
        row.or_else(|| LANES.iter().find(|l| l.4 == tmux).map(|l| l.0))
            .unwrap_or(WATCHDOG_KEY)
    }

    /// A builder's tmux command; `first`: a built commit the runner ships first (the watchdog's restart of a lane whose ship hung)
    pub(crate) fn runner_command(t: &str, name: &str, first: &str) -> String {
        let run = Program::run_line(Path::new(t));
        let (lane, builder) = match LaneBuilder::of_tmux(name) {
            Some(LaneBuilder { row, n }) => (
                if row.0 == "app" {
                    String::new()
                } else {
                    format!("LANE={} ", row.1)
                },
                if n >= 2 {
                    format!("BUILDER={n} ")
                } else {
                    String::new()
                },
            ),
            None => (String::new(), String::new()),
        };
        format!("{lane}{builder}FIRST={first} {NICE} {run} loop")
    }

    /// The tests job's tmux command (its own start again too)
    pub(crate) fn tests_command(t: &str) -> String {
        format!("{NICE} {} tests", Program::run_line(Path::new(t)))
    }

    /// The watchdog's tmux command: awake while it watches
    pub(crate) fn watchdog_command(t: &str) -> String {
        format!("{NICE} {} watch", Program::run_line(Path::new(t)))
    }

    /// A command that starts again, up to 12 times 10 s apart, while it ends with a failure: a respawn on a new build meets the
    /// program half written (2026-11-14: the watchdog never came back after a code change at 10:33). A clean end stays an end
    pub(crate) fn retried(command: &str) -> String {
        format!("n=0; until {command}; do n=$((n+1)); [ $n -ge 12 ] && break; sleep 10; done")
    }

    /// The command of a loop beside the runners: the health check every 30 s (the runners and the dev board read health.json), PR
    /// Watch's new error records triaged, the full suite on each release
    fn loop_command(t: &str, name: &str) -> String {
        match name {
            HEALTH => format!("{} health-loop", Program::run_line(Path::new(t))),
            ERRORS => format!("nice -n 10 {} errors", Program::run_line(Path::new(t))),
            _ => Self::tests_command(t),
        }
    }

    /// That loop started, once (the health loop, the errors loop, the tests job)
    pub(crate) fn start_named(&self, name: &str) {
        self.start_loop(
            name,
            &Self::loop_command(&self.w.tools.display().to_string(), name),
        );
    }

    /// The watchdog started, once
    pub(crate) fn start_watchdog(&self) {
        self.start_loop(
            WATCHDOG,
            &Self::watchdog_command(&self.w.tools.display().to_string()),
        );
    }

    /// The tests job started, once; a wait of its own (turned off by you) ends
    pub(crate) fn start_loop(&self, name: &str, command: &str) {
        let w = self.w;
        Holds::set_wait(&w.dir(), Self::key_of(name), "");
        if !w.tmux.has(name) {
            w.tmux.start(name, command);
        }
    }

    /// A runner started, its stop and its old wait gone first; false when it runs already
    pub(crate) fn start_runner(&self, name: &str, first: &str) -> bool {
        let w = self.w;
        if w.tmux.has(name) {
            return false;
        }
        w.remove(&format!("{MARK}{name}")); // started by hand: its old restart mark would end it again
        if LaneBuilder::of_tmux(name).map_or(true, |b| b.n < 2) {
            // an extra builder added to a lane that runs keeps the lane's "Stop after"
            let id = Self::key_of(name);
            Holds::set_text(&w.dir(), Kind::Stopped, id, "");
            Holds::set_wait(&w.dir(), id, "");
        }
        w.tmux.start(
            name,
            &Self::runner_command(&w.tools.display().to_string(), name, first),
        );
        true
    }

    /// A lane's builders started: builder 1 with `first`, then builders 2 to the lane's count (state/sessions.json, `<lane>.builders`)
    pub(crate) fn start_lane(&self, name: &str, first: &str) {
        self.start_runner(name, first);
        let Some(LaneBuilder { row, .. }) =
            LaneBuilder::of_tmux(name).filter(|b| BUILD_LANES.contains(&b.row.0))
        else {
            return;
        }; // the tools runner has one
        for n in 2..=LaneBuilder::builders_of(&self.w.read("sessions.json"), row.0) {
            self.start_runner(&LaneBuilder::tmux(name, n), "");
        }
    }

    /// The tag of a runner's lines in queue.log, by its tmux session
    fn tag_of_tmux(tmux: &str) -> String {
        LANES
            .iter()
            .find(|l| l.4 == tmux)
            .map(|l| tag_of(l.1))
            .unwrap_or_default()
    }

    /// start-<runner> (the board's Start on a runner's row): that runner alone runs, its stop gone; the others stay as they are
    /// (it starts the lane's other builders too)
    pub(crate) fn start_one(&self, command: &str) -> Told {
        let w = self.w;
        let Some((_, name, said)) = STARTS.iter().find(|s| s.0 == command) else {
            return Told::failed(2, format!("usage: prw-dev run {command}"));
        };
        self.start_lane(name, "");
        // a Start press says "started:", never "start:": the readers take every " start: " line for an item's build start
        w.say(&format!(
            "{}started: {said}, {}",
            Self::tag_of_tmux(name),
            w.who()
        ));
        lines(&[format!("{said}: tmux attach -t {name}")])
    }

    /// start-tests (the board's Start on the Tests job card): the tests job runs, whatever turned it off
    pub(crate) fn start_tests(&self) -> Told {
        self.start_named(TESTS);
        self.w.say(&format!(
            "tests: started: the tests job runs, {}",
            self.w.who()
        ));
        lines(&[format!("the tests job runs: tmux attach -t {TESTS}")])
    }

    /// stop-<runner>: that runner stops after the item it runs now; one a restart waits for loses its mark, so it stays stopped too
    pub(crate) fn stop_after(&self, command: &str) -> Told {
        let w = self.w;
        let Some((_, name, said)) = STOPS.iter().find(|s| s.0 == command) else {
            return Told::failed(2, format!("usage: prw-dev run {command}"));
        };
        Holds::set(
            &w.dir(),
            Kind::Stopped,
            Self::key_of(name),
            &json!({"at": w.stamp(), "why": ""}),
        );
        w.remove(&format!("{MARK}{name}"));
        for mark in w.named(&format!("{MARK}{name}-")) {
            w.remove(&mark); // its other builders' marks
        }
        w.say(&format!("stop: {said}, {}", w.who()));
        lines(&[said.to_string()])
    }

    /// Every lane's seen mark gone (state/lane-<lane>.json): what goes wrong while the watchdog is off is yours, and started again
    /// it looks only at what comes after
    fn forget_seen(&self) {
        let Ok(dir) = std::fs::read_dir(self.w.dir()) else {
            return;
        };
        for file in dir.flatten().map(|e| e.path()) {
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let lane = name
                .strip_prefix("lane-")
                .and_then(|n| n.strip_suffix(".json"));
            if lane.is_some_and(|l| {
                !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '_')
            }) && crate::cmds::files::object(&file).contains_key("seen")
            {
                let _ = update_record(&file, |marks| {
                    marks.remove("seen");
                });
            }
        }
    }

    /// stop-tests, stop-errors, unwatch: that loop ends now (start starts it), marked off so the watchdog leaves it
    pub(crate) fn turn_off(&self, command: &str) -> Told {
        let w = self.w;
        let Some((_, name, what)) = OFFS.iter().find(|o| o.0 == command) else {
            return Told::failed(2, format!("usage: prw-dev run {command}"));
        };
        Holds::set_wait(&w.dir(), Self::key_of(name), OFF_WHY);
        w.tmux.kill(name);
        if *name == WATCHDOG {
            self.forget_seen();
        }
        w.say(&format!("stop: {what} is off, {}", w.who()));
        lines(&[format!("{what} is off (start turns it on)")])
    }
}
