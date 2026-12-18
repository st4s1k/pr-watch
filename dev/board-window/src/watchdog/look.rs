use super::health::Health;
use super::lane::Lane;
use super::releases::Releases;
use super::seen::Seen;
use super::state::WatchState;
use super::stuck::Stuck;
use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use crate::reader::hang::{self, Note, Running, Step};
use crate::reader::jobs::{suite_minutes, walk};
use crate::reader::lanes::{stamp_at, text};
use crate::reader::procs::{self, Proc};
use crate::reader::shipping::ShipRun;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

static STOP: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"stopping|stopped \(STOP|the queue is empty|no progress on")
});
static OUTSIDE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^ended by SIG\w+ from outside"));
static MAINTAINERS: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"stopped \(STOP|the queue is empty"));
static RELEASE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^  release (v\S+) failed"));
static REPORT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\btee (\S*pr-watch-run\.\w+\.report)\b"));
static TESTS_JOB: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!(r"/{PROGRAM} run tests\b")).ok());
static SHIP: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!(r"/{PROGRAM} run ship ([0-9a-f]{{7,40}})\b")).ok());
static HEALTH_CHECK: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"prw-dev run health-check\b"));
static NEW_ERRORS: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^\d+ new: "));
static START: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^start: "));
static STEP: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^\d\d:\d\d "));

#[derive(Clone, Copy, Default)]
pub struct TheirLocks {
    pub lock: bool,
    pub cargo: bool,
}

pub struct Look<'a> {
    pub lines: &'a [String],
    pub log: &'a [String],
    pub now: Timestamp,
    pub table: &'a [Proc],
    pub tree: HashSet<String>,
    pub held: bool,
    pub locks: TheirLocks,
    pub lock: &'a str,
    pub steps: HashMap<String, Option<Timestamp>>,
    pub report: Option<Timestamp>,
    pub asleep: &'a [Note],
    pub yields: bool,
    pub held_at: Option<Timestamp>,
    pub born: Option<Timestamp>,
    pub waited_at: Option<Timestamp>,
    pub net_down: bool,
    pub net_at: Option<Timestamp>,
}

impl<'a> Look<'a> {
    pub(crate) fn at(
        state: &dyn WatchState,
        releases: &dyn Releases,
        health: &dyn Health,
        l: &Lane,
        s: &'a Seen,
    ) -> Look<'a> {
        let mut look = Look::of(l, s, &mut |answer| health.steps(answer), &mut |path| {
            releases.mtime(path)
        });
        let in_line = look
            .ship_now(l)
            .is_some_and(|(_, _, r)| hang::lock_waits(&r, look.locks.lock, look.locks.cargo));
        if in_line {
            state.set_lane_mark(l.key, "waited", &s.now.as_second().to_string());
        }
        look.waited_at = hang::waited_at(&state.lane_mark(l.key, "waited"));
        look
    }

    pub fn of(
        l: &Lane,
        s: &'a Seen,
        steps_of: &mut dyn FnMut(&str) -> String,
        mtime_of: &mut dyn FnMut(&str) -> Option<i64>,
    ) -> Look<'a> {
        let tree = procs::trees_in(&s.table, &s.panes, &[l.tmux]).remove(0);
        let (their_lock, their_cargo) = (
            procs::holds_elsewhere(&s.table, &tree, &s.pid)
                || procs::holds_elsewhere(&s.table, &tree, &s.train_pid),
            s.cargo
                .iter()
                .any(|pid| procs::holds_elsewhere(&s.table, &tree, pid)),
        );
        let mut steps: HashMap<String, Option<Timestamp>> = HashMap::new();
        for (answer, label) in procs::sessions_in(&s.table, &tree) {
            let step = hang::newest(
                Look::last_step(&steps_of(&answer), s.now),
                mtime_of(&format!("{answer}.live")).and_then(Look::at_ms),
            );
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
            .and_then(|at| Timestamp::from_second(*at).ok());
        Look {
            lines: Lane::lines_of(&s.own, l.key),
            log: &s.log,
            now: s.now,
            table: &s.table,
            locks: TheirLocks {
                lock: their_lock,
                cargo: their_cargo,
            },
            tree,
            held: s.held,
            lock: &s.lock,
            steps,
            report,
            asleep: &s.asleep,
            yields: s.yields,
            held_at: s.held_at,
            born,
            waited_at: None,
            net_down: s.net_down,
            net_at: s.net_at,
        }
    }

    fn at_ms(ms: i64) -> Option<Timestamp> {
        Timestamp::from_millisecond(ms).ok()
    }

    fn last_step(steps: &str, now: Timestamp) -> Option<Timestamp> {
        steps
            .lines()
            .rev()
            .filter(|l| STEP.is_match(l))
            .find_map(|l| hang::last_step(&l[..5], now))
    }

    pub fn life_files(table: &[Proc], tree: &HashSet<String>) -> Vec<String> {
        let before =
            |command: &str, at: usize| command[..at].rsplit(' ').next().unwrap_or("").to_string();
        let mut files = vec![];
        for p in table.iter().filter(|p| tree.contains(&p.pid)) {
            if let Some(report) = REPORT.captures(&p.command) {
                files.push(report[1].to_string());
            }
            if let Some(job) = TESTS_JOB
                .as_ref()
                .and_then(|re| re.find(&p.command))
                .map(|m| before(&p.command, m.start()))
                .filter(|dev| !dev.is_empty())
            {
                files.push(format!(
                    "{}/sessions/suite-*.log",
                    DevHome::of(&job).display()
                ));
            }
            if let Some(ship) = SHIP.as_ref().and_then(|re| re.captures(&p.command)) {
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
                ));
            }
        }
        files
    }

    pub fn said(line: &str) -> &str {
        text(line)
    }

    fn is_stop(words: &str) -> bool {
        !words.starts_with(' ') && STOP.is_match(words)
    }

    pub fn stop_in(lines: &[String], from: usize) -> Option<(usize, String)> {
        let (n, line) = lines
            .iter()
            .enumerate()
            .skip(from)
            .rev()
            .find(|(_, l)| Look::is_stop(Look::said(l)))?;
        (!MAINTAINERS.is_match(Look::said(line))).then(|| (n, line.clone()))
    }

    pub fn outside(lines: &[String]) -> Option<String> {
        let top = lines
            .iter()
            .rev()
            .map(|l| Look::said(l))
            .find(|words| !words.starts_with(' '))?;
        OUTSIDE.is_match(top).then(|| top.trim().to_string())
    }

    pub fn ended(lines: &[String]) -> bool {
        lines
            .iter()
            .rev()
            .find(|l| !Look::said(l).starts_with(' '))
            .is_some_and(|top| Look::is_stop(Look::said(top)))
    }

    pub fn release_in(lines: &[String], from: usize) -> Option<(usize, String, String)> {
        lines.iter().enumerate().skip(from).find_map(|(n, l)| {
            RELEASE
                .captures(Look::said(l))
                .map(|m| (n, l.clone(), m[1].to_string()))
        })
    }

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

    fn open_since(lines: &[String], open: &Regex, label: &str) -> Option<Timestamp> {
        for l in lines.iter().rev() {
            if hang::room_wait(Look::said(l)) {
                return None;
            }
            if hang::room_again(Look::said(l)) {
                return stamp_at(l);
            }
            if hang::session_end(Look::said(l), label) {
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

    fn ship_now(&self, lane: &Lane) -> Option<(String, String, Running)> {
        let ShipRun { sha, secs, pid } =
            procs::ship_run(self.table, &self.tree).filter(|_| lane.key != "tools")?;
        let start = hang::since(self.now, secs);
        let r = hang::ship_stage(self.lines, start, &hang::usuals(self.lines, self.log))?;
        Some((sha, pid, r))
    }

    fn shipping(&self, lane: &Lane) -> Option<Stuck> {
        let (sha, pid, r) = self
            .ship_now(lane)
            .filter(|(_, _, r)| !hang::waits(r, self.held, self.locks.lock, self.locks.cargo))?;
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
        };
        Some(Stuck {
            stage,
            since: r.since,
            usual: r.usual,
            id: format!("{pid} {sha}{later}"),
            sha,
            step: r.session.and_then(|s| self.step_of(s)),
        })
    }

    fn session_stage(label: &str) -> Option<&'static str> {
        match label {
            "fix" => Some("Fix"),
            "plan" => Some("Plan"),
            "review" => Some("Review"),
            _ => None,
        }
    }

    pub fn is_health_check(command: &str) -> bool {
        HEALTH_CHECK.is_match(command)
    }

    pub fn running(&self, lane: &Lane) -> Vec<Stuck> {
        match lane.key {
            "health" => {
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
                            suite_minutes(self.log)
                                .filter(|m| *m != 0)
                                .unwrap_or(45)
                                .to_f64()
                                .unwrap_or_default(),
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
                let named = procs::labels(self.table);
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
                let sessions = (!self.held)
                    .then(|| {
                        self.table
                            .iter()
                            .filter(|p| self.tree.contains(&p.pid))
                            .filter_map(|p| {
                                let (_, label) = procs::live_of(&p.command)?;
                                let stage = Look::session_stage(label)?;
                                let usual = match label {
                                    "fix" => hang::usuals(self.lines, self.log).fix,
                                    _ => hang::session_minutes(self.lines, label, 10.0),
                                };
                                Some(Stuck {
                                    stage,
                                    since: hang::since(self.now, p.secs),
                                    usual,
                                    sha: String::new(),
                                    id: p.pid.clone(),
                                    step: self.step_of(label),
                                })
                            })
                    })
                    .into_iter()
                    .flatten();
                self.shipping(lane)
                    .into_iter()
                    .chain(build)
                    .chain(sessions)
                    .collect()
            }
        }
    }

    pub fn life_of(&self, s: &Stuck) -> Option<Timestamp> {
        let when =
            |stages: &[&str], at: Option<Timestamp>| at.filter(|_| stages.contains(&s.stage));
        let lane_line = (!matches!(s.stage, "Fix" | "Plan" | "Review"))
            .then(|| hang::last_at(self.lines))
            .flatten();
        let signs = [
            lane_line,
            s.step,
            when(&["suite", "Tests", "Push"], self.report),
            when(&["Push", "Check"], self.born),
            when(&["triage", "Build", "Fix", "Plan", "Review"], self.held_at),
            when(&["Check", "Tests", "Push", "Release"], self.waited_at),
            self.net_at,
        ];
        signs.into_iter().flatten().max()
    }

    pub fn stuck_in(&self, lane: &Lane) -> Option<Stuck> {
        if self.yields || self.net_down {
            return None;
        }
        self.running(lane)
            .into_iter()
            .find(|r| hang::stuck(self.now, r.since, self.life_of(r), r.usual, self.asleep))
    }
}

#[cfg(test)]
#[path = "tests/look.rs"]
mod tests;
