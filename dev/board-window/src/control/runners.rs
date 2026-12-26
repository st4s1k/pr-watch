use super::health::{watchdog_dead, watchdog_look_of};
use super::holds::{Holds, Kind, OFF_WHY, WATCHDOG_KEY};
use super::sessionhost::{EnvVar, ExecSpec};
use super::start::STOPPED;
use super::worker::{LaneWorker, BUILD_LANES};
use super::{lines, not_saved, tag_of, World};
use crate::cmds::files::{update_record, Who};
use crate::cmds::told::Told;
use crate::program::{Program, UTILITY};
use crate::reader::doctors::LANES;
use crate::watchdog::watch::UP;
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
pub(crate) const MARK: &str = ".restart-";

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

pub(crate) struct LoopSessions<'a> {
    pub(crate) w: &'a World<'a>,
}

impl LoopSessions<'_> {
    pub(crate) fn running(&self) -> Vec<(String, &'static str)> {
        self.listed().unwrap_or_default()
    }

    pub(crate) fn listed(&self) -> Result<Vec<(String, &'static str)>, crate::Error> {
        let names = self.w.host.listed()?;
        Ok(names
            .into_iter()
            .filter_map(|name| LaneWorker::of_tmux(&name).map(|b| (name, b.row.0)))
            .collect())
    }

    pub(crate) fn key_of(tmux: &str) -> &'static str {
        let row = LaneWorker::of_tmux(tmux).map(|b| b.row.0);
        row.or_else(|| LANES.iter().find(|l| l.4 == tmux).map(|l| l.0))
            .unwrap_or(WATCHDOG_KEY)
    }

    pub(crate) fn runner_spec(tools: &Path, name: &str, first: &str) -> Option<ExecSpec> {
        if !first.is_empty() && !crate::ship::valid_sha(first) {
            return None;
        }
        let mut env = Vec::new();
        if let Some(LaneWorker { row, n }) = LaneWorker::of_tmux(name) {
            if row.0 != "app" {
                env.push(EnvVar::new("LANE", row.1));
            }
            if n >= 2 {
                env.push(EnvVar::new("WORKER", n.to_string()));
            }
        }
        env.push(EnvVar::new("FIRST", first));
        Some(ExecSpec {
            env,
            argv: Program::utility_argv(tools, &["loop"]),
        })
    }

    pub(crate) fn tests_command(t: &str) -> String {
        format!("{UTILITY} {} tests", Program::run_line(Path::new(t)))
    }

    pub(crate) fn watchdog_command(t: &str) -> String {
        format!("{UTILITY} {} watch", Program::run_line(Path::new(t)))
    }

    pub(crate) fn retried(command: &str) -> String {
        format!("n=0; until {command}; do n=$((n+1)); [ $n -ge 12 ] && break; sleep 10; done")
    }

    fn loop_command(t: &str, name: &str) -> String {
        match name {
            HEALTH => format!("{UTILITY} {} health-loop", Program::run_line(Path::new(t))),
            ERRORS => format!("{UTILITY} {} errors", Program::run_line(Path::new(t))),
            _ => Self::tests_command(t),
        }
    }

    pub(crate) fn start_named(&self, name: &str) {
        self.start_loop(
            name,
            &Self::loop_command(&self.w.tools.display().to_string(), name),
        );
    }

    pub(crate) fn revive_watchdog(&self) -> Told {
        let w = self.w;
        let up = match w.host.check(WATCHDOG) {
            Ok(up) => up,
            Err(why) => {
                eprintln!("{why}");
                return lines(&[]);
            }
        };
        let dead = watchdog_dead(
            &w.now,
            w.there(STOPPED),
            &Holds::shown(&w.dir()),
            up,
            watchdog_look_of(w),
        );
        let said = match dead {
            None => return lines(&[]),
            Some(_) if !up => "tray: the watchdog was not running, started it",
            Some(_) if (w.running)(&super::restart::Restarts::doctor_pattern(w.tools)) => {
                return lines(&[])
            }
            Some(_) => {
                w.host.kill(WATCHDOG);
                "tray: the watchdog made no look in 10 min, started it again"
            }
        };
        self.start_watchdog();
        w.say(said);
        lines(&[said.to_string()])
    }

    pub(crate) fn start_watchdog(&self) {
        if !self.w.host.has(WATCHDOG) {
            self.w.touch(UP);
        }
        self.start_loop(
            WATCHDOG,
            &Self::watchdog_command(&self.w.tools.display().to_string()),
        );
    }

    pub(crate) fn start_loop(&self, name: &str, command: &str) {
        let w = self.w;
        let key = Self::key_of(name);
        if let Err(why) = Holds::set_wait(&w.dir(), key, "") {
            w.say(&format!("holds: {key} wait not saved: {why}"));
        }
        if !w.host.has(name) {
            w.host.start(name, command);
        }
    }

    pub(crate) fn start_runner(&self, name: &str, first: &str) -> bool {
        let w = self.w;
        if w.host.has(name) {
            return false;
        }
        let Some(spec) = Self::runner_spec(w.tools, name, first) else {
            w.say(&format!("runner: refused invalid sha for {name}: {first}"));
            return false;
        };
        if LaneWorker::of_tmux(name).is_none_or(|b| b.n < 2) {
            let id = Self::key_of(name);
            if let Err(why) = Holds::set_text(&w.dir(), Kind::Stopped, id, "") {
                w.say(&format!("holds: {id} stop not saved: {why}"));
            }
            if let Err(why) = Holds::set_wait(&w.dir(), id, "") {
                w.say(&format!("holds: {id} wait not saved: {why}"));
            }
        }
        w.host.start_exec(name, &spec);
        w.remove(&format!("{MARK}{name}"));
        true
    }

    pub(crate) fn start_lane(&self, name: &str, first: &str) {
        self.start_runner(name, first);
        let Some(LaneWorker { row, .. }) =
            LaneWorker::of_tmux(name).filter(|b| BUILD_LANES.contains(&b.row.0))
        else {
            return;
        };
        for n in 2..=LaneWorker::workers_of(&self.w.read("sessions.json"), row.0) {
            self.start_runner(&LaneWorker::tmux(name, n), "");
        }
    }

    fn tag_of_tmux(tmux: &str) -> String {
        LANES
            .iter()
            .find(|l| l.4 == tmux)
            .map(|l| tag_of(l.1))
            .unwrap_or_default()
    }

    pub(crate) fn start_one(&self, command: &str) -> Told {
        let w = self.w;
        let Some((_, name, said)) = STARTS.iter().find(|s| s.0 == command) else {
            return Told::failed(2, format!("usage: prw-dev run {command}"));
        };
        let key = Self::key_of(name);
        let mut out = vec![];
        if w.by != Who::Autoscale
            && Holds::shown(&w.dir())
                .stopped
                .get(key)
                .is_some_and(|stop| stop.by_you)
        {
            if let Err(why) = Holds::set_text(&w.dir(), Kind::Stopped, key, "") {
                let note = format!("the stops in state/holds.json could not be taken back: {why}");
                w.say(&note);
                out.push(note);
            }
        }
        self.start_lane(name, "");
        w.say(&format!(
            "{}started: {said}, {}",
            Self::tag_of_tmux(name),
            w.who()
        ));
        out.push(format!("{said}: {}", super::attach_hint(name)));
        lines(&out)
    }

    pub(crate) fn start_tests(&self) -> Told {
        self.start_named(TESTS);
        self.w.say(&format!(
            "tests: started: the tests job runs, {}",
            self.w.who()
        ));
        lines(&[format!("the tests job runs: {}", super::attach_hint(TESTS))])
    }

    pub(crate) fn stop_after(&self, command: &str, why: &str) -> Told {
        let w = self.w;
        let Some((_, name, said)) = STOPS.iter().find(|s| s.0 == command) else {
            return Told::failed(2, format!("usage: prw-dev run {command}"));
        };
        let why = why.trim();
        if let Err(why) = Holds::set(
            &w.dir(),
            Kind::Stopped,
            Self::key_of(name),
            &json!({"at": w.stamp(), "why": why, "by": "you"}),
        ) {
            return not_saved(w, "stopped", &why);
        }
        w.remove(&format!("{MARK}{name}"));
        for mark in w.named(&format!("{MARK}{name}-")) {
            w.remove(&mark);
        }
        let line = format!("stop: {said}, {}", w.who());
        w.say(&if why.is_empty() {
            line
        } else {
            format!("{line} · {why}")
        });
        lines(&[said.to_string()])
    }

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

    pub(crate) fn turn_off(&self, command: &str) -> Told {
        let w = self.w;
        let Some((_, name, what)) = OFFS.iter().find(|o| o.0 == command) else {
            return Told::failed(2, format!("usage: prw-dev run {command}"));
        };
        if let Err(why) = Holds::set_wait(&w.dir(), Self::key_of(name), OFF_WHY) {
            return not_saved(w, "stopped", &why);
        }
        w.host.kill(name);
        if *name == WATCHDOG {
            self.forget_seen();
        }
        w.say(&format!("stop: {what} is off, {}", w.who()));
        lines(&[format!("{what} is off (start turns it on)")])
    }
}
