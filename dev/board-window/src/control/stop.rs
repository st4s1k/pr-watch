use super::holds::{Holds, Kind};
use super::runners::{
    LoopSessions, BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, RESTART, STOP, TESTFIX, TESTS, TOOLS,
    WATCHDOG,
};
use super::start::STOPPED;
use super::worker::{tools_flight, LaneWorker, BUILD_LANES};
use super::{lines, refused, World};
use crate::cmds::docsweep::sweep::DOCS_SWEEP;
use crate::cmds::files;
use crate::cmds::groomcheck::SWEEP;
use crate::cmds::told::Told;
use crate::loops::digs::DIG;
use crate::program::Program;
use crate::reader::doctors::{LANES, RUNNERS};
use crate::ship::lane::Lane;
use crate::watchdog::daily::OPTIMIZER;
use jiff::Zoned;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

const LOOK: u64 = 5;
const GONE: u32 = 10;
const STOPPED_BY_YOU: &str = "Stopped by you";

const LOOPS: [(&str, &str); 8] = [
    (QUEUE, "the runner"),
    (BUGS, "the bug runner"),
    (TESTFIX, "the tests runner"),
    (TOOLS, "the tools runner"),
    (REFACTOR, "the Refactor runner"),
    (TESTS, "the tests job"),
    (ERRORS, "the errors loop"),
    (WATCHDOG, "the watchdog"),
];
const LOCKS: [(&str, &str); 2] = [
    (".ship.lock", "a push or release"),
    (".tools-land.lock", "a tools merge"),
];
const BUILDS: [&str; 8] = [
    "dev",
    "bugs",
    "testfix",
    "refactor",
    "fix",
    "bugfix",
    "testfix-fix",
    "refactor-fix",
];

pub(crate) struct StopAll<'a> {
    pub(crate) w: &'a World<'a>,
}

impl StopAll<'_> {
    pub(crate) fn stops_now(text: &str) -> bool {
        text.lines()
            .next()
            .and_then(|l| l.strip_suffix(" now"))
            .is_some_and(|time| !time.contains(' '))
    }

    fn more_workers(&self) -> Vec<(String, String)> {
        let mut found: Vec<_> = LoopSessions { w: self.w }
            .running()
            .into_iter()
            .filter_map(|(name, _)| {
                LaneWorker::of_tmux(&name)
                    .filter(|b| b.n >= 2)
                    .map(|b| (name, format!("{}'s worker {}", b.row.3, b.n)))
            })
            .collect();
        found.sort();
        found
    }

    fn more_folders(&self) -> Vec<String> {
        let sessions = self.w.read("sessions.json");
        let mut all = vec![];
        for row in LANES
            .iter()
            .take(RUNNERS)
            .filter(|l| BUILD_LANES.contains(&l.0))
        {
            let ran = LoopSessions { w: self.w }
                .running()
                .into_iter()
                .filter_map(|(name, _)| {
                    LaneWorker::of_tmux(&name)
                        .filter(|b| b.row.0 == row.0)
                        .map(|b| b.n)
                });
            for n in (2..=LaneWorker::workers_of(&sessions, row.0)).chain(ran.filter(|n| *n >= 2)) {
                let lane = Lane::of(row.1, &n.to_string(), "", "");
                all.extend([lane.dev, lane.fix]);
            }
        }
        all.sort();
        all.dedup();
        all
    }

    fn say(&self, line: &str) {
        self.w.say(&format!("stop: {line}"));
    }

    fn append(&self, name: &str, line: &str) {
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.w.state(name))
        {
            let _ = writeln!(file, "{line}");
        }
    }

    fn stamp_of(at: &Zoned) -> String {
        at.strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }

    pub(crate) fn stop_all(&self, how: &str, why: &str) -> Told {
        let w = self.w;
        if how != "now" && how != "after" {
            return refused("prw-dev run stop-all now|after".into());
        }
        if w.read(STOPPED).lines().any(|l| l.starts_with("ended ")) {
            return lines(&["stopped already: prw-dev run start starts everything".to_string()]);
        }
        let why = why.trim();
        let _ = std::fs::create_dir_all(w.dir());
        let _ = std::fs::write(w.state(STOPPED), format!("{} {how}\n", w.stamp()));
        if how == "now" {
            self.say("Stop pressed (now): a push, a release or a tools merge under way finishes, then everything ends");
        } else {
            for id in LANES.iter().take(RUNNERS).map(|l| l.0) {
                Holds::set(
                    &w.dir(),
                    Kind::Stopped,
                    id,
                    &json!({"at": w.stamp(), "why": why, "by": "you"}),
                );
            }
            let line = "Stop pressed (after the current items): each loop finishes its item, then everything ends";
            self.say(&if why.is_empty() {
                line.to_string()
            } else {
                format!("{line} · {why}")
            });
        }
        if !w.tmux.has(STOP) {
            w.tmux.start(
                STOP,
                &format!("LANE= {} stop-wait", Program::run_line(w.tools)),
            );
        }
        let way = if how == "now" {
            "now"
        } else {
            "after the current items"
        };
        lines(&[format!("stopping {way} (state/STOPPED)")])
    }

    fn under_way(&self) -> String {
        let w = self.w;
        let on: Vec<&str> = LOCKS
            .iter()
            .filter(|(lock, _)| {
                w.read(&format!("{lock}/pid"))
                    .trim()
                    .parse::<i32>()
                    .is_ok_and(|pid| w.ends.alive(pid))
            })
            .map(|(_, what)| *what)
            .collect();
        if on.is_empty() {
            String::new()
        } else {
            format!("{} under way", on.join(", "))
        }
    }

    fn still_on(&self) -> String {
        let legacy = self.w.ends.legacy_tmux_sessions();
        let alive = |name: &str| self.w.tmux.has(name) || legacy.iter().any(|s| s == name);
        let mut on: Vec<String> = LOOPS
            .iter()
            .filter(|(name, _)| alive(name))
            .map(|(_, what)| what.to_string())
            .collect();
        for (name, what) in self.more_workers() {
            if !on.contains(&what) {
                on.push(what);
            }
            let _ = name;
        }
        for name in &legacy {
            if let Some(worker) = LaneWorker::of_tmux(name) {
                if worker.n >= 2 {
                    let what = format!("{} #{}", worker.row.2, worker.n);
                    if !on.contains(&what) {
                        on.push(what);
                    }
                }
            }
        }
        if on.is_empty() {
            String::new()
        } else {
            format!("{}, on their items", on.join(", "))
        }
    }

    pub(crate) fn stop_wait(&self) -> Told {
        let w = self.w;
        w.tmux.kill(RESTART);
        for mark in w.named(".restart-") {
            w.remove(&mark);
        }
        w.remove(".restarting");
        let mut said = String::new();
        while w.there(STOPPED) {
            let what = if Self::stops_now(&w.read(STOPPED)) {
                self.under_way()
            } else {
                self.still_on()
            };
            if what.is_empty() {
                self.end_all();
                break;
            }
            if what != said {
                self.append(STOPPED, &format!("waits: {what}"));
                self.say(&format!("waits: {what}"));
                said = what;
            }
            (w.sleep)(LOOK);
        }
        lines(&[])
    }

    fn end_sessions(&self) {
        let w = self.w;
        let mut left = w.ends.sessions();
        for pid in &left {
            (w.end)(*pid);
        }
        for _ in 0..GONE {
            left.retain(|pid| w.ends.alive(*pid));
            if left.is_empty() {
                return;
            }
            (w.sleep)(1);
        }
    }

    fn keep(&self, dir: &Path, name: &str, why: &str) {
        let last = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        match self.w.ends.keep_work(dir, name, why) {
            Some((branch, true)) => self.say(&format!(
                "kept what {last} had uncommitted: branch {branch}"
            )),
            Some((_, false)) => self.say(&format!(
                "could not keep what {last} had uncommitted (git -C {} status)",
                dir.display()
            )),
            None => {}
        }
    }

    fn tests_off(&self, at: &str) {
        let path = self.w.state("tests-job.json");
        let mut job = files::object(&path);
        job.insert("state".into(), json!("off"));
        job.insert("at".into(), json!(at));
        let _ = files::put_beside(&path, &files::pretty(&Value::Object(job)));
    }

    fn end_all(&self) {
        let w = self.w;
        self.append(STOPPED, "ending");
        for name in LOOPS.iter().map(|l| l.0).chain([HEALTH]) {
            w.tmux.kill(name);
        }
        for (name, _) in self.more_workers() {
            w.tmux.kill(&name);
        }
        for name in [SWEEP, DOCS_SWEEP, DIG, OPTIMIZER] {
            w.tmux.kill(name);
        }
        w.drain_legacy_tmux();
        self.end_sessions();
        w.ends.free_origin();
        for name in BUILDS
            .iter()
            .map(std::string::ToString::to_string)
            .chain(["tools".to_string()])
            .chain(self.more_folders())
        {
            self.keep(&w.ends.work(&name), &name, STOPPED_BY_YOU);
        }
        self.tests_off(&Self::stamp_of(&w.ends.now()));
        for n in 1..=LaneWorker::workers_of(&w.read("sessions.json"), "tools") {
            let file = tools_flight(n);
            let flight = w.read(&file);
            if flight.contains("\"by\": \"runner\"")
                && (flight.contains("\"stage\": \"build\"")
                    || flight.contains("\"stage\": \"check\""))
            {
                w.remove(&file);
            }
        }
        self.append(STOPPED, &format!("ended {}", Self::stamp_of(&w.ends.now())));
        self.say(
            "everything ended (stopped by you); Start (prw-dev run start) starts it all again",
        );
    }
}
