use super::health::Health;
use super::lane::Lane;
use super::releases::Releases;
use super::seen::Seen;
use super::state::WatchState;
use super::stuck::Stuck;
use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use crate::reader::hang::{self, Note, Usual};
use crate::reader::jobs::suite_minutes;
use crate::reader::lanes::{stamp_at, text};
use crate::reader::procs::{self, Proc};
use crate::standing::{self, Standing, Stop, Verdict, WaitWhy};
use jiff::Timestamp;
use num_traits::ToPrimitive;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

static OUTSIDE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^ended by SIG\w+ from outside"));
static RELEASE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^  release (v\S+) failed"));
static REPORT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\btee (\S*pr-watch-run\.\w+\.report)\b"));
static TESTS_JOB: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!(r"/{PROGRAM} run tests\b")).ok());
static SHIP: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!(r"/{PROGRAM} run ship ([0-9a-f]{{7,40}})\b")).ok());
static TOOLS_LAND: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(&format!(r"/{PROGRAM} run tools-land\b")).ok());
static HEALTH_CHECK: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"prw-dev run health-check\b"));
static STEP: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^\d\d:\d\d "));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopHit {
    pub at: i64,
    pub line_idx: Option<usize>,
    pub line: String,
}

pub struct Look<'a> {
    pub lines: &'a [String],
    pub log: &'a [String],
    pub now: Timestamp,
    pub table: &'a [Proc],
    pub tree: HashSet<String>,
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
    pub standing: Option<&'a Standing>,
    pub ship_standing: Option<&'a Standing>,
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
            .live_ship()
            .filter(|(ship, _)| ship.stop.is_none() && look.pid_alive(ship.pid))
            .is_some_and(|(ship, _)| {
                ship.waits.is_some_and(|w| {
                    matches!(
                        w.why,
                        WaitWhy::Lock
                            | WaitWhy::CargoSlot
                            | WaitWhy::MergeTrain
                            | WaitWhy::TestsJob
                    )
                })
            });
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
        let lines = Lane::lines_of(&s.own, l.key);
        let standing = Standing::usable(
            s.standings.get(&Standing::worker_file(l.key)),
            standing::runner_start(lines),
        );
        let ship_standing = s.standings.get(&Standing::ship_file(l.key));
        Look {
            lines,
            log: &s.log,
            now: s.now,
            table: &s.table,
            tree,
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
            standing,
            ship_standing,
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
            if let Some(dev) = TOOLS_LAND
                .as_ref()
                .and_then(|re| re.find(&p.command))
                .map(|m| before(&p.command, m.start()))
                .filter(|dev| !dev.is_empty())
            {
                files.push(format!(
                    "{}/sessions/tools-check-*.log",
                    DevHome::of(&dev).display()
                ));
            }
        }
        files
    }

    pub fn said(line: &str) -> &str {
        text(line)
    }

    pub fn outside(lines: &[String]) -> Option<String> {
        let top = lines
            .iter()
            .rev()
            .map(|l| Look::said(l))
            .find(|words| !words.starts_with(' '))?;
        OUTSIDE.is_match(top).then(|| top.trim().to_string())
    }

    pub fn stop_for(&self, from: usize, seen_stop: Option<i64>) -> Option<StopHit> {
        let s = self.standing?;
        let stop = s
            .stop
            .filter(|stop| !stop.is_maintainers() && *stop != Stop::Restart)?;
        if seen_stop.is_some_and(|seen| seen >= s.at) {
            return None;
        }
        let stop_min = s.at - s.at.rem_euclid(60);
        if let Some((n, line)) = self
            .lines
            .iter()
            .enumerate()
            .skip(from)
            .rev()
            .find(|(_, l)| {
                let said = Look::said(l);
                !said.starts_with(' ')
                    && !said.starts_with("started: ")
                    && stamp_at(l).is_some_and(|t| t.as_second() >= stop_min)
            })
        {
            return Some(StopHit {
                at: s.at,
                line_idx: Some(n),
                line: line.clone(),
            });
        }
        Some(StopHit {
            at: s.at,
            line_idx: None,
            line: format!("0000-00-00 00:00 {}", stop.words()),
        })
    }

    pub fn ended_for(&self) -> bool {
        self.standing
            .is_some_and(|s| s.stop.is_some_and(|stop| stop != Stop::Restart))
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

    fn step_of(&self, label: &str) -> Option<Timestamp> {
        self.steps.get(label).copied().flatten()
    }

    pub fn is_health_check(command: &str) -> bool {
        HEALTH_CHECK.is_match(command)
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
            when(&["suite", "Check", "Tests", "Push"], self.report),
            when(&["Push", "Check"], self.born),
            when(&["triage", "Build", "Fix", "Plan", "Review"], self.held_at),
            when(&["Check", "Tests", "Push", "Release"], self.waited_at),
            self.net_at,
        ];
        signs.into_iter().flatten().max()
    }

    fn pid_alive(&self, pid: i32) -> bool {
        pid <= 0 || self.table.iter().any(|p| p.pid == pid.to_string())
    }

    fn stuck_from_standing(
        &self,
        s: &Standing,
        usuals: &Usual,
        sha: String,
        id: String,
    ) -> Option<Stuck> {
        let since = Timestamp::from_second(s.since).unwrap_or(self.now);
        let cand = Stuck {
            stage: s.stage.watchdog_name(),
            since,
            usual: s.usual_for(usuals),
            sha,
            id,
            step: s
                .stage
                .session_label()
                .and_then(|label| self.step_of(label)),
        };
        let life = self.life_of(&cand);
        match s.judge(usuals, self.asleep, life, self.pid_alive(s.pid), self.now) {
            Verdict::Stuck { usual, .. } => Some(Stuck { usual, ..cand }),
            Verdict::Runs | Verdict::Waits | Verdict::Stopped => None,
        }
    }

    fn live_ship(&self) -> Option<(&'a Standing, String)> {
        let ship_run = procs::ship_run(self.table, &self.tree)?;
        let ship_start = hang::since(self.now, ship_run.secs);
        let ship = Standing::usable(self.ship_standing, Some(ship_start))?;
        Some((ship, ship_run.sha))
    }

    pub fn stuck_in(&self, lane: &Lane) -> Option<Stuck> {
        if self.yields || self.net_down {
            return None;
        }
        let mut usuals = hang::usuals(self.lines, self.log);
        usuals.suite = suite_minutes(self.log)
            .filter(|m| *m != 0)
            .unwrap_or(45)
            .to_f64()
            .unwrap_or_default();
        if !matches!(lane.key, "health" | "tests" | "errors" | "tools") {
            if let Some((ship, sha)) = self.live_ship() {
                let id = format!("{} {} {}", ship.pid, sha, ship.since);
                if let Some(stuck) = self.stuck_from_standing(ship, &usuals, sha, id) {
                    return Some(stuck);
                }
            }
        }
        let s = self.standing?;
        let id = if s.pid > 0 {
            format!("{} {}", s.pid, s.since)
        } else {
            format!("{} {}", s.stage.watchdog_name(), s.since)
        };
        self.stuck_from_standing(s, &usuals, String::new(), id)
    }
}

#[cfg(test)]
#[path = "tests/look.rs"]
mod tests;
