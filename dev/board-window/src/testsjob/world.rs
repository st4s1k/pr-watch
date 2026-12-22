use super::actions::{ActionsClient, ActionsRun, ActionsSuite, SAID_FILE, SEEN_FILE};
use super::bugs::BugWorld;
use super::bugworld::Bugs;
use super::item::Item;
use super::lock::Lock;
use super::slept::Slept;
use super::sonarlook::{Scan, Seen, SonarWorld};
use super::state::{JobFile, Step};
use super::suite::Ran;
use super::systems::{BrokenList, OpenBug, System, SystemsWorld, BUGS};
use super::yielding::Yielding;
use super::{JobWorld, TestsJob, TestsWorld};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::{pretty, put_unique};
use crate::cmds::limited;
use crate::cmds::optimizer::open_waiting_topic;
use crate::cmds::sonarissues::{all_issues, scan_error, Issue};
use crate::cmds::sonarscan::{sonar_api, sonar_cli, sonar_text};
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::testsweep::TestSweep;
use crate::control::holds::{Holds, ALL};
use crate::control::id_of;
use crate::control::runners::{LoopSessions, TESTS};
use crate::error::IoAt;
use crate::loops::cmd::LoopCmd;
use crate::loops::pass::Pass;
use crate::reader::releases::newest_release;
use crate::reader::Kept;
use crate::ship::cargo::Cargo;
use crate::ship::ciworld::RealCi;
use crate::ship::macwait::{Hold, MacWait, POLL};
use crate::ship::suite::Suite;
use crate::ship::world::Real as Ship;
use crate::ship::{release::ShipRelease, short};
use crate::Error;
use jiff::Zoned;
use serde_json::{json, Value};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const STARTED: &str = "sonar: started its stopped container";
const SCAN_LIMIT: Duration = Duration::from_mins(30);
const SEEN: &str = "sonar-seen.json";
const OPEN: &str = "/api/issues/search?componentKeys=pr-watch&issueStatuses=OPEN,CONFIRMED";

pub struct Real {
    pub ship: Ship,
    pub cargo: PathBuf,
    asked: Hold,
}

impl Real {
    pub fn on(ship: Ship) -> Real {
        Real {
            ship,
            cargo: Cargo::home(),
            asked: Hold::default(),
        }
    }

    pub fn at(tools: &Path) -> Real {
        Real::on(Ship::at(tools, ""))
    }

    pub fn test_passes(&mut self, sha: &str, tests: &[String]) -> bool {
        let what = format!("recheck on {}", short(sha));
        let _slot = self.ship.take_slot(
            &Cargo::slots_in(&self.cargo)[0],
            &what,
            &format!("runs {what}"),
            None,
        );
        TestsJob::test_passes(self, sha, tests)
    }

    pub fn release_suite(&mut self, sha: &str) -> Suite {
        if let Some(suite) = TestsJob::try_actions_suite(self, sha) {
            return suite;
        }
        let what = format!("release suite of {}", short(sha));
        let _slot = self.ship.take_slot(
            &Cargo::slots_in(&self.cargo)[0],
            &what,
            &format!("runs the {what}"),
            None,
        );
        TestsJob::local_release_suite(self, sha)
    }

    fn suite_log_at(tools: &Path, sha: &str) -> String {
        DevHome::of(tools)
            .join("sessions")
            .join(format!("suite-{}.log", short(sha)))
            .display()
            .to_string()
    }

    pub(super) fn test(&self) -> PathBuf {
        self.ship.work.join("test")
    }

    fn mark(&self, name: &str) -> String {
        fs::read_to_string(self.ship.state(name))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn set_mark(&self, name: &str, text: &str) {
        let _ = fs::write(self.ship.state(name), format!("{text}\n"));
    }

    fn swept(&mut self, sweep: Result<String, Error>) {
        if let Err(why) = sweep {
            self.say(&format!("  target-sweep: {why}"));
        }
    }

    fn yielding(&mut self, log: &Path, root: &Path, command: &[String], append: bool) -> Ran {
        let (ship, asked) = (&mut self.ship, &mut self.asked);
        Yielding::run(
            log,
            root,
            command,
            &mut || MacWait::waiting(&*ship, asked),
            Duration::from_secs(POLL),
            append,
        )
    }

    fn steps(&mut self, cargo: &str, names: &[String], jobs: u32, log: &Path) -> Ran {
        let root = Cargo::rust_root(&self.test());
        let nextest = |extra: &[&str]| -> Vec<String> {
            let mut words: Vec<String> = [
                cargo,
                "nextest",
                "run",
                "--no-fail-fast",
                "--test-threads",
                &jobs.to_string(),
            ]
            .map(String::from)
            .to_vec();
            words.extend(extra.iter().map(ToString::to_string));
            if !names.is_empty() {
                words.extend([
                    "--no-tests=pass".to_string(),
                    "-E".to_string(),
                    names
                        .iter()
                        .map(|name| Cargo::nextest_filter(name))
                        .collect::<Vec<_>>()
                        .join(" | "),
                ]);
            }
            words
        };
        let plain = self.yielding(log, &root, &nextest(&["--workspace"]), false);
        let Ran::Done { status: first, .. } = plain else {
            return plain;
        };
        if first == 127 {
            return plain;
        }
        let ran = match self.yielding(
            log,
            &root,
            &nextest(&["-p", "prw-window", "--features", "dev"]),
            true,
        ) {
            Ran::Done { status, lines } => Ran::Done {
                status: if first == 0 { status } else { first },
                lines,
            },
            yielded @ Ran::Yielded(_) => return yielded,
        };
        let Ran::Done { status, .. } = ran else {
            return ran;
        };
        if !names.is_empty() {
            return ran;
        }
        let doctests: Vec<String> = [cargo, "test", "--doc", "--workspace"]
            .map(String::from)
            .to_vec();
        match self.yielding(log, &root, &doctests, true) {
            Ran::Done { status: doc, lines } => Ran::Done {
                status: if status == 0 { doc } else { status },
                lines,
            },
            yielded @ Ran::Yielded(_) => yielded,
        }
    }
}

impl JobWorld for Real {
    fn now(&mut self) -> Zoned {
        Zoned::now()
    }
    fn say(&mut self, line: &str) {
        Bugs(&self.ship).say(line);
    }
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String) {
        Bugs(&self.ship).add(item, lane)
    }
}

impl BugWorld for Real {
    fn queue(&mut self) -> String {
        Bugs(&self.ship).queue()
    }
    fn tests_job(&mut self, step: Step, tag: &str, test: &str) {
        Bugs(&self.ship).tests_job(step, tag, test);
    }
    fn flaky_log(&mut self) -> String {
        Bugs(&self.ship).flaky_log()
    }
    fn flaky(&mut self, line: &str) {
        Bugs(&self.ship).flaky(line);
    }
    fn fixed_after(&mut self, test: &str, run: &str) -> Option<String> {
        Bugs(&self.ship).fixed_after(test, run)
    }
}

impl SystemsWorld for Real {
    fn listed(&mut self, system: System) -> Result<Vec<String>, Error> {
        BrokenList::of(&self.ship.q.tools).read(system)
    }

    fn list(&mut self, system: System, names: &[String]) {
        BrokenList::of(&self.ship.q.tools).write(system, names);
    }

    fn list_path(&mut self, system: System) -> String {
        BrokenList::of(&self.ship.q.tools)
            .path(system)
            .display()
            .to_string()
    }

    fn topic_open(&mut self, topic: &str) -> bool {
        crate::topics::read(&self.ship.q.tools, topic).is_some_and(|t| !t.closed())
    }

    fn open_topic(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String) {
        let file = DevHome::of(&self.ship.q.tools).join(format!("topics/{topic}.md"));
        let before = fs::read_to_string(&file).ok();
        let added = open_waiting_topic(&self.ship.q.tools, topic, text, brief);
        if !added.ok {
            let _ = match before {
                Some(old) => put_unique(&file, &old),
                None => fs::remove_file(&file).at("topic file"),
            };
        }
        (added.ok, added.said)
    }

    fn open_bugs(&mut self) -> Vec<OpenBug> {
        let pairs = &self.ship.q.pairs;
        pairs
            .in_dir(BUGS)
            .into_iter()
            .chain(pairs.in_dir("parked/bugs"))
            .map(|item| OpenBug {
                body: pairs.md(&item),
                title: item.title,
            })
            .collect()
    }
}

impl TestsWorld for Real {
    fn stopped(&mut self) -> bool {
        LoopCmd::stopped(&self.ship.q.tools)
    }

    fn paused(&mut self) -> bool {
        let paused = Holds::read(&DevHome::of(&self.ship.q.tools).join("state")).paused;
        paused.contains_key(ALL) || paused.contains_key(&id_of("tests"))
    }

    fn nap(&mut self, seconds: u64) {
        LoopCmd::nap(&self.ship.q.tools, seconds);
    }

    fn holds(&mut self, hold: &mut Hold) -> bool {
        hold.told.clone_from(&self.asked.told);
        let held = MacWait::holds(&self.ship, hold, "tests: ");
        self.asked.told.clone_from(&hold.told);
        held
    }

    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error> {
        self.ship.mac_waits()
    }

    fn newest_tag(&mut self) -> String {
        self.ship.q.branch.quiet(
            &self.ship.q.branch.repo,
            &["fetch", "-q", "--tags", "origin"],
            self.ship.loud,
        );
        newest_release(&mut Kept::default(), &self.ship.q.branch.repo)
    }

    fn scanned_tag(&mut self) -> String {
        self.mark(".scanned-tag")
    }

    fn scanned(&mut self, tag: &str) {
        self.set_mark(".scanned-tag", tag);
    }

    fn code(&mut self) -> String {
        Pass::own_code()
    }

    fn again(&mut self) {
        let command = LoopSessions::retried(&LoopSessions::tests_command(
            &self.ship.q.tools.display().to_string(),
        ));
        crate::control::restart_detached(&self.ship.q.tools, TESTS, &command);
    }

    fn checkout(&mut self, sha: &str) -> String {
        let test = self.test();
        if !test.is_dir() {
            self.ship.git(&[
                "worktree",
                "add",
                "-q",
                "--detach",
                &test.display().to_string(),
                sha,
            ]);
        }
        let ran = self
            .ship
            .q
            .branch
            .run(&test, &["checkout", "-q", "--detach", sha], "");
        if ran.ok() {
            return String::new();
        }
        ran.stderr
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("git checkout failed")
            .to_string()
    }

    fn index_lock(&mut self) -> Option<Lock> {
        Lock::of(&self.ship.q, &self.test())
    }

    fn unlock(&mut self) {
        Lock::remove(&self.ship.q, &self.test());
    }

    fn suite_log(&mut self, sha: &str) -> String {
        Self::suite_log_at(&self.ship.q.tools, sha)
    }

    fn run(&mut self, names: &[String], jobs: u32, log: &str) -> Ran {
        let (tools, test, home) = (self.ship.q.tools.clone(), self.test(), self.cargo.clone());
        let _ = Path::new(log).parent().map(fs::create_dir_all);
        let cargo = home.join("bin/cargo");
        if !cargo.exists() {
            let line = format!("{}: not found", cargo.display());
            let _ = fs::write(log, format!("{line}\n"));
            return Ran::Done {
                status: 127,
                lines: vec![line],
            };
        }
        let whole = names.is_empty();
        if whole {
            self.swept(TargetSweep::stamp(&self.cargo, &tools, &test));
        }
        let ran = self.steps(&cargo.display().to_string(), names, jobs, Path::new(log));
        if whole {
            self.swept(TargetSweep::used(&tools, &self.cargo, &test));
        }
        let _ = TestSweep::run(&tools, &[test.display().to_string()]);
        ran
    }

    fn seconds(&mut self) -> f64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0.0, |at| at.as_secs_f64())
    }

    fn slept(&mut self) -> f64 {
        Slept::mac(&DevHome::of(&self.ship.q.tools).join("state"))
    }

    fn has_actions(&mut self) -> bool {
        RealCi::has_github_origin(&self.ship)
    }

    fn actions_suite(&mut self, sha: &str) -> ActionsSuite {
        let log = self.suite_log(sha);
        let tools = self.ship.q.tools.clone();
        ActionsClient::new(&self.ship).run_suite(sha, &log, &mut || LoopCmd::stopped(&tools))
    }

    fn latest_actions_run(&mut self) -> Result<Option<ActionsRun>, Error> {
        let seen = self.seen_actions_run();
        let tools = self.ship.q.tools.clone();
        ActionsClient::new(&self.ship).latest_run(&seen, &mut |sha| Self::suite_log_at(&tools, sha))
    }

    fn seen_actions_run(&mut self) -> String {
        self.mark(SEEN_FILE)
    }

    fn mark_actions_run(&mut self, id: &str) {
        self.set_mark(SEEN_FILE, id);
    }

    fn say_once(&mut self, line: &str) {
        if self.mark(SAID_FILE) != line {
            self.set_mark(SAID_FILE, line);
            self.say(line);
        }
    }

    fn suite_runs(&mut self) -> bool {
        let now = self.now();
        JobFile {
            path: &self.ship.state("tests-job.json"),
        }
        .running(&now)
    }
}

impl SonarWorld for Real {
    fn main_commit(&mut self) -> String {
        self.ship
            .git(&["rev-parse", "origin/main"])
            .stdout
            .trim()
            .to_string()
    }

    fn seen(&mut self) -> Result<Option<Seen>, Error> {
        let text = match fs::read_to_string(self.ship.state(SEEN)) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Error::Unread(format!("{SEEN} cannot be read ({e})"))),
        };
        let kept: Value = serde_json::from_str(&text).unwrap_or_default();
        let Some(keys) = kept["keys"].as_array() else {
            return Err(Error::Unread(format!("{SEEN} does not parse")));
        };
        let text = |key: &str| kept[key].as_str().unwrap_or("").to_string();
        Ok(Some(Seen {
            keys: keys
                .iter()
                .filter_map(|key| key.as_str().map(String::from))
                .collect(),
            commit: text("commit"),
            at: text("at"),
        }))
    }

    fn save_seen(&mut self, seen: &Seen) {
        let _ = put_unique(
            &self.ship.state(SEEN),
            &pretty(&json!({ "keys": seen.keys, "commit": seen.commit, "at": seen.at })),
        );
    }

    fn scan(&mut self) -> Scan {
        let Ok(program) = std::env::current_exe() else {
            return Scan {
                failed: Some("no word".to_string()),
                ..Scan::default()
            };
        };
        let mut scan = Command::new(program);
        scan.args(["run", "sonar-rescan", "--quiet"])
            .env("PR_WATCH_TOOLS", &self.ship.q.tools)
            .stdin(Stdio::null());
        let ended = limited::run(&mut scan, SCAN_LIMIT, &|| false, &mut |child| {
            unsafe { libc::kill(child.id().cast_signed(), libc::SIGTERM) };
        });
        let note = ended.log.contains(STARTED).then(|| STARTED.to_string());
        let said = scan_said(&ended.log);
        match ended.status {
            _ if ended.timed_out => Scan {
                failed: Some("the scan took more than 30 min".to_string()),
                note,
                ..Scan::default()
            },
            0 => Scan {
                note,
                ..Scan::default()
            },
            3 => Scan {
                skipped: Some(said.unwrap_or("no word".to_string())),
                note,
                ..Scan::default()
            },
            _ => Scan {
                failed: Some(said.unwrap_or("no word".to_string())),
                note,
                ..Scan::default()
            },
        }
    }

    fn issues(&mut self) -> Result<Vec<Issue>, Error> {
        all_issues(
            &sonar_cli(),
            "pr-watch",
            "&impactSoftwareQualities=RELIABILITY,SECURITY",
        )
    }

    fn maintainability(&mut self) -> Result<u64, Error> {
        let answer = sonar_api(
            &sonar_cli(),
            "get",
            &format!("{OPEN}&impactSoftwareQualities=MAINTAINABILITY&ps=1"),
            None,
        )?;
        answer["total"]
            .as_u64()
            .ok_or_else(|| Error::Failed("sonar api: no total in its answer".to_string()))
    }

    fn messages(&mut self, from: &str, to: &str) -> Vec<String> {
        if from.is_empty() {
            return vec![];
        }
        let log = self
            .ship
            .git(&["log", "--format=%B%x00", &format!("{from}..{to}")]);
        if !log.ok() {
            return vec![];
        }
        log.stdout
            .split('\0')
            .filter(|message| !message.trim().is_empty())
            .map(String::from)
            .collect()
    }

    fn mark_false(&mut self, key: &str, why: &str) -> Result<(), Error> {
        sonar_text(
            &sonar_cli(),
            "post",
            "/api/issues/add_comment",
            Some(&json!({ "issue": key, "text": why }).to_string()),
        )?;
        sonar_text(
            &sonar_cli(),
            "post",
            "/api/issues/do_transition",
            Some(&json!({ "issue": key, "transition": "falsepositive" }).to_string()),
        )?;
        Ok(())
    }

    fn sonar_line(&mut self, text: &str) {
        JobFile {
            path: &self.ship.state("tests-job.json"),
        }
        .sonar_line(text);
    }
}

fn scan_said(log: &str) -> Option<String> {
    let body: String = log
        .lines()
        .filter(|line| line.trim() != STARTED)
        .collect::<Vec<_>>()
        .join("\n");
    let said = scan_error(&body);
    (!said.is_empty()).then_some(said)
}

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
