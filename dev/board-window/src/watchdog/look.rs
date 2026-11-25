// What runs in a lane now and whether it is stuck (reader/hang.rs's rule: past three times its usual time, at least 10 min, no
// new line from the lane, no new step from the session, the Mac's sleep not counted), how a runner ended, and a release that
// failed. Pure: what is seen comes in as a Look (the world's part of it is in seen.rs). It was devboard/hooks/reader/lanehang.ts
// and runner/ts/trouble.ts; tests/watchstuck.rs.
use super::lane::Lane;
use super::seen::Seen;
use super::stuck::Stuck;
use super::WatchWorld;
use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use crate::reader::hang::{self, Note, Step};
use crate::reader::jobs::{suite_minutes, walk};
use crate::reader::lanes::{stamp_at, text};
use crate::reader::procs::{self, Proc};
use jiff::Timestamp;
use regex::Regex;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static STOP: LazyLock<Regex> =
    LazyLock::new(|| re(r"stopping|stopped \(STOP|the queue is empty|no progress on")); // the maintainer's too
static MAINTAINERS: LazyLock<Regex> = LazyLock::new(|| re(r"stopped \(STOP|the queue is empty")); // the maintainer's stop, or the end: no trouble
static RELEASE: LazyLock<Regex> = LazyLock::new(|| re(r"^  release (v\S+) failed"));
static REPORT: LazyLock<Regex> = LazyLock::new(|| re(r"\btee (\S*pr-watch-run\.\w+\.report)\b"));
static TESTS_JOB: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"/{PROGRAM} run tests\b"))); // the tests job: its suite writes sessions/suite-<sha7>.log
static SHIP: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"/{PROGRAM} run ship ([0-9a-f]{{7,40}})\b")));
static HEALTH_CHECK: LazyLock<Regex> = LazyLock::new(|| re(r"prw-dev run health-check\b"));
static NEW_ERRORS: LazyLock<Regex> = LazyLock::new(|| re(r"^\d+ new: "));
static START: LazyLock<Regex> = LazyLock::new(|| re(r"^start: "));
static STEP: LazyLock<Regex> = LazyLock::new(|| re(r"^\d\d:\d\d "));

/// What is seen of one lane. `tree`: its tmux session's processes and all under them; `their_lock`, `their_cargo`: a process
/// outside this lane's tree holds the ship lock, the cargo tests lock (its turn); `steps`: each of its sessions' newest step, by its label;
/// `report`: when a running suite's or ship's files were last written to; `born`: when the newest process of its tree was first seen
pub struct Look<'a> {
    pub lines: &'a [String],
    pub log: &'a [String],
    pub now: Timestamp,
    pub table: &'a [Proc],
    pub tree: HashSet<String>,
    pub held: bool,
    pub their_lock: bool,
    pub their_cargo: bool,
    pub lock: &'a str,
    pub steps: HashMap<String, Option<Timestamp>>,
    pub report: Option<Timestamp>,
    pub asleep: &'a [Note],
    pub yields: bool,
    pub held_at: Option<Timestamp>,
    pub born: Option<Timestamp>,
}

impl<'a> Look<'a> {
    /// What it sees of one lane: its lines, its processes, its sessions' steps, the locks
    pub(crate) fn at(w: &mut dyn WatchWorld, l: &Lane, s: &'a Seen) -> Look<'a> {
        let world = RefCell::new(w);
        Look::of(
            l,
            s,
            &mut |answer| world.borrow_mut().steps(answer),
            &mut |path| world.borrow_mut().mtime(path),
        )
    }

    /// What is seen of one lane: its lines, its processes, its sessions' newest steps (`steps_of`: a session's <answer>.live), the
    /// newest write to its suite's or ship's files (`mtime_of`: ms since 1970), and whether a process outside its tree
    /// holds a lock
    pub fn of(
        l: &Lane,
        s: &'a Seen,
        steps_of: &mut dyn FnMut(&str) -> String,
        mtime_of: &mut dyn FnMut(&str) -> Option<i64>,
    ) -> Look<'a> {
        let tree = procs::trees_in(&s.table, &s.panes, &[l.tmux]).remove(0);
        let (their_lock, their_cargo) = (
            procs::holds_elsewhere(&s.table, &tree, &s.pid),
            s.cargo
                .iter()
                .any(|pid| procs::holds_elsewhere(&s.table, &tree, pid)),
        );
        let mut steps: HashMap<String, Option<Timestamp>> = HashMap::new();
        for (answer, label) in procs::sessions_in(&s.table, &tree) {
            let step = Look::last_step(&steps_of(&answer), s.now); // a session that works is no hang, though its lane is quiet
            let newest = hang::newest(steps.get(&label).copied().flatten(), step);
            steps.insert(label, newest);
        }
        let report = Look::life_files(&s.table, &tree)
            .iter()
            .filter_map(|path| mtime_of(path))
            .max()
            .and_then(Look::at_ms);
        let born = tree
            .iter()
            .filter_map(|pid| s.first_seen.get(pid))
            .max()
            .and_then(|at| Timestamp::from_second(*at).ok()); // never ps's start time
        Look {
            lines: Lane::lines_of(&s.own, l.key),
            log: &s.log,
            now: s.now,
            table: &s.table,
            their_lock,
            their_cargo,
            tree,
            held: s.held,
            lock: &s.lock,
            steps,
            report,
            asleep: &s.asleep,
            yields: s.yields,
            held_at: s.held_at,
            born,
        }
    }

    fn at_ms(ms: i64) -> Option<Timestamp> {
        Timestamp::from_millisecond(ms).ok()
    }

    /// A session's newest step among its <answer>.live lines ("15:54 read   a.rs")
    fn last_step(steps: &str, now: Timestamp) -> Option<Timestamp> {
        steps
            .lines()
            .rev()
            .filter(|l| STEP.is_match(l))
            .find_map(|l| hang::last_step(&l[..5], now))
    }

    /// The files a running suite or ship's Tests writes to: the tests job's sessions/suite-<sha7>.log (a star for the sha), the report
    /// file tests/run.sh tees a suite into, and the ship's tests logs and cargo log in its tools folder. A slow suite writes lines to
    /// them all along, though its lane writes none until the end (2026-10-27: a doctor for a gap of seconds)
    pub fn life_files(table: &[Proc], tree: &HashSet<String>) -> Vec<String> {
        let before =
            |command: &str, at: usize| command[..at].rsplit(' ').next().unwrap_or("").to_string(); // the path before it
        let mut files = vec![];
        for p in table.iter().filter(|p| tree.contains(&p.pid)) {
            if let Some(report) = REPORT.captures(&p.command) {
                files.push(report[1].to_string());
            }
            if let Some(job) = TESTS_JOB
                .find(&p.command)
                .map(|m| before(&p.command, m.start()))
                .filter(|dev| !dev.is_empty())
            {
                files.push(format!(
                    "{}/sessions/suite-*.log",
                    DevHome::of(&job).display()
                )); // any sha: one suite runs at a time
            }
            if let Some(ship) = SHIP.captures(&p.command) {
                let (dev, sha) = (
                    before(&p.command, ship.get(0).map_or(0, |m| m.start())),
                    &ship[1][..7],
                );
                files.extend(["", "-main"].map(|x| {
                    format!(
                        "{}/sessions/tests-{sha}{x}.log",
                        DevHome::of(&dev).display()
                    )
                }));
                files.push(format!(
                    "{}/sessions/cargo-{sha}.log",
                    DevHome::of(&dev).display()
                )); // the cargo check's (nextest writes nothing while it lists)
            }
        }
        files
    }

    /// A line's words, after its time
    pub fn said(line: &str) -> &str {
        text(line)
    }

    fn is_stop(words: &str) -> bool {
        !words.starts_with(' ') && STOP.is_match(words)
    }

    /// The newest stop in `lines` from line `from` on: its number and line; none when there is none, or it is the maintainer's
    pub fn stop_in(lines: &[String], from: usize) -> Option<(usize, String)> {
        let (n, line) = lines
            .iter()
            .enumerate()
            .skip(from)
            .rev()
            .find(|(_, l)| Look::is_stop(Look::said(l)))?;
        (!MAINTAINERS.is_match(Look::said(line))).then(|| (n, line.clone()))
    }

    /// The runner said why it ended: its newest line of its own is a stop (the steps under it, indented, are no word of its: a
    /// doctor's push or park after the maintainer's stop)
    pub fn ended(lines: &[String]) -> bool {
        lines
            .iter()
            .rev()
            .find(|l| !Look::said(l).starts_with(' '))
            .is_some_and(|top| Look::is_stop(Look::said(top)))
    }

    /// The first release that failed in `lines` from line `from` on: its number, its line and its version
    pub fn release_in(lines: &[String], from: usize) -> Option<(usize, String, String)> {
        lines.iter().enumerate().skip(from).find_map(|(n, l)| {
            RELEASE
                .captures(Look::said(l))
                .map(|m| (n, l.clone(), m[1].to_string()))
        })
    }

    /// The processes of the lane, for the doctor: pid, how long it runs, its command's start
    pub fn procs(&self) -> Vec<String> {
        let line = |p: &Proc| {
            format!(
                "{} · {} min · {}",
                p.pid,
                p.secs / 60,
                p.command
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(160)
                    .collect::<String>()
            )
        };
        self.table
            .iter()
            .filter(|p| self.tree.contains(&p.pid))
            .map(line)
            .take(30)
            .collect()
    }

    /// A session opened by its last `open` line and not ended by its "<label> session: " line: since when
    fn open_since(lines: &[String], open: &Regex, label: &str) -> Option<Timestamp> {
        let end = format!("  {label} session: ");
        for l in lines.iter().rev() {
            if Look::said(l).starts_with(&end) {
                return None;
            }
            if open.is_match(Look::said(l)) {
                return stamp_at(l);
            }
        }
        None
    }

    fn step_of(&self, label: &str) -> Option<Timestamp> {
        self.steps.get(label).copied().flatten()
    }

    /// A ship's stage that runs, unless it waits on purpose (a session while held, the other runner's turn at a lock)
    fn shipping(&self, lane: &Lane) -> Option<Stuck> {
        let (sha, secs, pid) =
            procs::ship_run(self.table, &self.tree).filter(|_| lane.key != "tools")?;
        let start = hang::since(self.now, secs);
        let r = hang::ship_stage(self.lines, start, &hang::usuals(self.lines, self.log))
            .filter(|r| !hang::waits(r, self.held, self.their_lock, self.their_cargo))?;
        let stage = match r.step {
            Step::Check => "Check",
            Step::Tests => "Tests",
            Step::Push => "Push",
            Step::Release => "Release",
        };
        let later = if r.first {
            String::new()
        } else {
            format!(" {}", r.since.as_millisecond())
        }; // the ship's first stage: its time is ps's
        Some(Stuck {
            stage,
            since: r.since,
            usual: r.usual,
            id: format!("{pid} {sha}{later}"),
            sha,
            step: r.session.and_then(|s| self.step_of(s)),
        })
    }

    /// Whether that command line is the health loop's check (`prw-dev run health-check`)
    pub fn is_health_check(command: &str) -> bool {
        HEALTH_CHECK.is_match(command)
    }

    /// What runs in the lane now, each since when, with its usual minutes: a ship's stage and a build side by side
    pub fn running(&self, lane: &Lane) -> Vec<Stuck> {
        match lane.key {
            "health" => {
                // prw-dev run health-check, every 30 s: its process, never the file (others write it too)
                let check = self
                    .table
                    .iter()
                    .find(|p| self.tree.contains(&p.pid) && Look::is_health_check(&p.command));
                check
                    .map(|c| Stuck {
                        stage: "health check",
                        usual: 0.5,
                        sha: String::new(),
                        id: c.pid.clone(),
                        since: hang::since(self.now, c.secs),
                        step: None,
                    })
                    .into_iter()
                    .collect()
            }
            "tests" => {
                let (runs, _) = walk(self.log);
                let start = runs
                    .last()
                    .filter(|run| run.is_open())
                    .and_then(|run| run.start);
                start
                    .map(|at| {
                        Stuck::from_line(
                            "suite",
                            at,
                            suite_minutes(self.log).filter(|m| *m != 0).unwrap_or(45) as f64,
                            None,
                        )
                    })
                    .into_iter()
                    .collect()
            }
            "errors" => {
                let since = if self.held {
                    None
                } else {
                    Look::open_since(self.lines, &NEW_ERRORS, "triage")
                };
                since
                    .map(|at| {
                        Stuck::from_line(
                            "triage",
                            at,
                            hang::session_minutes(self.lines, "triage", 10.0),
                            self.step_of("triage"),
                        )
                    })
                    .into_iter()
                    .collect()
            }
            _ => {
                let named = procs::labels(self.table); // the build session runs: live beside claude says build
                let building = self.table.iter().any(|p| {
                    self.tree.contains(&p.pid)
                        && named.get(&p.ppid).is_some_and(|label| label == "build")
                });
                let since = if building && !self.held {
                    Look::open_since(self.lines, &START, "build")
                } else {
                    None
                };
                let build = since.map(|at| {
                    Stuck::from_line(
                        "Build",
                        at,
                        hang::usuals(self.lines, self.log).build,
                        self.step_of("build"),
                    )
                });
                self.shipping(lane).into_iter().chain(build).collect()
            }
        }
    }

    /// Its newest sign of life: its lane's newest line, its session's newest step, a suite's or a ship's tests' newest report line, a
    /// new process in the lane's tree (a test program), and for a Claude session the end of the last hold (the maintainer,
    /// 2026-10-28: a network pause is no run time)
    pub fn life_of(&self, s: &Stuck) -> Option<Timestamp> {
        let when =
            |stages: &[&str], at: Option<Timestamp>| at.filter(|_| stages.contains(&s.stage));
        let signs = [
            hang::last_at(self.lines),
            s.step,
            when(&["suite", "Tests", "Push"], self.report),
            when(&["Push", "Check"], self.born),
            when(&["triage", "Build"], self.held_at),
        ];
        signs.into_iter().flatten().max()
    }

    /// The lane's stage or session stuck now, none when none is: a session whose steps go on is not, nor one that only waited for
    /// the Mac to wake, nor a lane that holds for a ticket session's wait for the Mac
    pub fn stuck_in(&self, lane: &Lane) -> Option<Stuck> {
        if self.yields {
            return None;
        }
        self.running(lane)
            .into_iter()
            .find(|r| hang::stuck(self.now, r.since, self.life_of(r), r.usual, self.asleep))
    }
}
