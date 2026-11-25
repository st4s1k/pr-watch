// The board's Stop, once node's (runner/ts/stop.ts; the maintainer, 2026-10-07: "a [ Stop ] button, which would also be a graceful
// shutdown of all devboard operations and sessions, different from pause ... Stop/Start would be a bit more agressive, terminal,
// still graceful"). `stop` and `stop-all now|after` write state/STOPPED; the end runs in tmux pr-watch-stop (`stop-wait`), so the
// caller never waits. Stop now: no Claude session and no push starts any more; a push or release under way (the ship lock) or a
// tools merge (its land lock) finishes; then every loop ends and every runner session with it. After the current items: each loop
// finishes its item and ends by itself, then the same. state/STOPPED: "<time> now|after", a "waits: <what>" line for each wait,
// "ending" and "ended <time>" at the end. Kept: the queues, the logs, the branches; what a build left uncommitted goes on
// a new branch stopped/<folder>-<time>. Never touched: the maintainer's own sessions. Every builder of every lane ends too, and
// its two work folders are kept. The groom and docs sweeps end too. The processes, git and origin come in as `Ends` (stopworld.rs).
// Start, the end of the stop, is start.rs.
use super::builder::{LaneBuilder, BUILD_LANES};
use super::holds::{Holds, Kind};
use super::runners::{
    LoopSessions, BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, RESTART, STOP, TESTFIX, TESTS, TOOLS,
    WATCHDOG,
};
use super::start::STOPPED;
use super::{lines, refused, World};
use crate::cmds::docsweep::sweep::DOCS_SWEEP;
use crate::cmds::files;
use crate::cmds::groomcheck::SWEEP;
use crate::cmds::told::Told;
use crate::program::Program;
use crate::reader::doctors::{LANES, RUNNERS};
use crate::ship::lane::Lane;
use jiff::Zoned;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

/// Seconds between two looks while the end waits
const LOOK: u64 = 5;
/// Looks of one second the runners' sessions get to be gone
const GONE: u32 = 10;
/// The kept commit's message starts so
const STOPPED_BY_YOU: &str = "Stopped by you";

/// The loops the end waits for and ends, as the board names them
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
/// The work folders of the builds; the tools runner's `tools` is one too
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

/// The Stop in one world
pub(crate) struct StopAll<'a> {
    pub(crate) w: &'a World<'a>,
}

impl StopAll<'_> {
    /// Whether state/STOPPED's text asks Stop now: its first line is "<time> now" (after the current items: "<time> after"). The Stop
    /// reads it (stop_wait), and so does the ship lock, which none takes while stopping now (ship/hold.rs)
    pub(crate) fn stops_now(text: &str) -> bool {
        text.lines()
            .next()
            .and_then(|l| l.strip_suffix(" now"))
            .is_some_and(|time| !time.contains(' '))
    }

    /// The builders from 2 up that run, by their tmux session and the words the board says for them
    fn more_builders(&self) -> Vec<(String, String)> {
        let mut found: Vec<_> = LoopSessions { w: self.w }
            .running()
            .into_iter()
            .filter_map(|(name, _)| {
                LaneBuilder::of_tmux(&name)
                    .filter(|b| b.n >= 2)
                    .map(|b| (name, format!("{}'s builder {}", b.row.3, b.n)))
            })
            .collect();
        found.sort();
        found
    }

    /// The work folders of the builders from 2 up: those of each count in sessions.json, and of each one that runs
    fn more_folders(&self) -> Vec<String> {
        let sessions = self.w.read("sessions.json");
        let mut all = vec![];
        for row in LANES
            .iter()
            .take(RUNNERS)
            .filter(|l| BUILD_LANES.contains(&l.0))
        {
            let own = Lane::of(row.1, "", "", "").dev;
            let ran = LoopSessions { w: self.w }
                .running()
                .into_iter()
                .filter_map(|(name, _)| {
                    LaneBuilder::of_tmux(&name)
                        .filter(|b| b.row.0 == row.0)
                        .map(|b| b.n)
                });
            for n in (2..=LaneBuilder::builders_of(&sessions, row.0)).chain(ran.filter(|n| *n >= 2))
            {
                let (dev, fix) = LaneBuilder::folders(&own, n);
                all.extend([dev, fix]);
            }
        }
        all.sort();
        all.dedup();
        all
    }

    /// A queue.log line of Stop
    fn say(&self, line: &str) {
        self.w.say(&format!("stop: {line}"));
    }

    /// A line at the end of state/<name>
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

    /// stop-all now|after; pressed again before the end, the latest way counts
    pub(crate) fn stop_all(&self, how: &str) -> Told {
        let w = self.w;
        if how != "now" && how != "after" {
            return refused("prw-dev run stop-all now|after".into());
        }
        if w.read(STOPPED).lines().any(|l| l.starts_with("ended ")) {
            return lines(&["stopped already: prw-dev run start starts everything".to_string()]);
        }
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
                    &json!({"at": w.stamp(), "why": ""}),
                ); // each runner ends after its item
            }
            self.say("Stop pressed (after the current items): each loop finishes its item, then everything ends");
        }
        if !w.tmux.has(STOP) {
            w.tmux.start(
                STOP,
                &format!("LANE= {} stop-wait", Program::run_line(&w.tools)),
            );
        }
        let way = if how == "now" {
            "now"
        } else {
            "after the current items"
        };
        lines(&[format!("stopping {way} (state/STOPPED)")])
    }

    /// What Stop now lets finish: a push or release (the ship lock), a tools merge (its land lock)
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

    /// What After the current items waits for: each loop that has not ended yet
    fn still_on(&self) -> String {
        let mut on: Vec<String> = LOOPS
            .iter()
            .filter(|(name, _)| self.w.tmux.has(name))
            .map(|(_, what)| what.to_string())
            .collect();
        on.extend(self.more_builders().into_iter().map(|(_, what)| what));
        if on.is_empty() {
            String::new()
        } else {
            format!("{}, on their items", on.join(", "))
        }
    }

    /// stop-wait, the end (tmux pr-watch-stop): a restart under way starts no runner again; each wait is said once, in STOPPED and
    /// queue.log; after Start it ends nothing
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

    /// The runners' Claude sessions still alive: ended, not kept for a resume; then up to 10 s for them to be gone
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

    /// What <dir> had uncommitted goes on a branch (queue/branch.rs), said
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

    /// tests-job.json says the tests job is off
    fn tests_off(&self, at: &str) {
        let path = self.w.state("tests-job.json");
        let mut job = files::object(&path);
        job.insert("state".into(), json!("off"));
        job.insert("at".into(), json!(at));
        let _ = files::put_beside(&path, &files::pretty(&Value::Object(job)));
    }

    /// Every loop ends, then what is left of the runners' sessions; the lock on origin is let go; what a build left uncommitted is
    /// kept; the tests job and the tools' In flight say nothing runs
    fn end_all(&self) {
        let w = self.w;
        self.append(STOPPED, "ending");
        for name in LOOPS.iter().map(|l| l.0).chain([HEALTH]) {
            w.tmux.kill(name);
        }
        for (name, _) in self.more_builders() {
            w.tmux.kill(&name);
        }
        // the sweeps end too (the maintainer's tray: Stop all ends all the devboard's sessions)
        for name in [SWEEP, DOCS_SWEEP] {
            w.tmux.kill(name);
        }
        self.end_sessions();
        w.ends.free_origin();
        for name in BUILDS
            .iter()
            .map(|n| n.to_string())
            .chain(["tools".to_string()])
            .chain(self.more_folders())
        {
            self.keep(&w.ends.work(&name), &name, STOPPED_BY_YOU);
        }
        self.tests_off(&Self::stamp_of(&w.ends.now()));
        let flight = w.read("tools-flight.json");
        if flight.contains("\"by\": \"runner\"")
            && (flight.contains("\"stage\": \"build\"") || flight.contains("\"stage\": \"check\""))
        {
            w.remove("tools-flight.json"); // the tools' In flight: nothing builds now
        }
        self.append(STOPPED, &format!("ended {}", Self::stamp_of(&w.ends.now()))); // the wait can take minutes: the time now
        self.say(
            "everything ended (stopped by you); Start (prw-dev run start) starts it all again",
        );
    }
}
