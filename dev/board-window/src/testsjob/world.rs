// The tests job's world, read and written for real: git in the clone and in the test checkout (the work folder `test`) with its
// index.lock (gitlock.rs), cargo nextest under the one cargo lock, stopped while a ticket session waits for the Mac
// (yielding.rs), what a run takes (git's changed files, `cargo metadata`), the clocks, the switches in state/, .tested-tag,
// .changed-since and .night-ran, the program's own stamp and the job's start again in its tmux pane. The bug items' world is
// bugworld.rs, and the two looks after a run are lookworld.rs. Twin of runner/ts/testsworld.mjs and pickworld.mjs, which are
// gone; tests/testsjobreal.rs.
use super::bugs::BugWorld;
use super::pick::{packages_of, Pkg};
use super::state::Step;
use super::suite::Ran;
use super::{gitlock, yielding, Item, JobWorld, Lock, TestsWorld};
use crate::cmds::{targetsweep, testsweep};
use crate::control::holds::{self, ALL};
use crate::control::runners::{tests_command, TESTS};
use crate::control::id_of;
use crate::loops::cmd as loops;
use crate::loops::lane::stamp_of;
use crate::reader::holds::iso;
use crate::reader::jobclock;
use crate::reader::testsjob::newest_release;
use crate::ship::cargo::{self, nextest_filter, rust_root};
use crate::ship::macwait::{self, Hold, MacWait, POLL};
use crate::ship::world::{quiet_git, Real as Ship};
use crate::ship::{short, World as _};
use jiff::{Timestamp, Zoned};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};
pub use super::bugworld::Bugs;
pub use yielding::run_yielding;


/// The tests job's world of one tools folder. `cargo`: cargo's own folder, ~/.cargo; `asked`: the failed read of the Mac's waits
/// said last, by a look or during a run
pub struct Real {
    pub ship: Ship,
    pub cargo: PathBuf,
    asked: Hold,
}

/// The cargo lock, let go when dropped: every way out of a run lets go
struct Free(PathBuf);

impl Drop for Free {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Real {
    pub fn on(ship: Ship) -> Real {
        Real { ship, cargo: cargo::home(), asked: Hold::default() }
    }

    /// No runner: no LANE names it, so no runner's own Pause holds it
    pub fn at(tools: &Path) -> Real {
        Real::on(Ship::at(tools, ""))
    }

    /// The test checkout
    pub(super) fn test(&self) -> PathBuf {
        self.ship.work.join("test")
    }

    fn mark(&self, name: &str) -> String {
        fs::read_to_string(self.ship.state(name)).unwrap_or_default().trim().to_string()
    }

    fn set_mark(&self, name: &str, text: &str) {
        let _ = fs::write(self.ship.state(name), format!("{text}\n"));
    }

    /// A sweep of the build files that failed is a line
    fn swept(&mut self, sweep: Result<String, String>) {
        if let Err(why) = sweep {
            self.say(&format!("  target-sweep: {why}"));
        }
    }

    /// One command of a run into `log`, stopped while a ticket session waits for the Mac
    fn yielding(&mut self, log: &Path, root: &Path, command: &[String], append: bool) -> Ran {
        let (ship, asked) = (&mut self.ship, &mut self.asked);
        run_yielding(log, root, command, &mut || macwait::waiting(ship, asked), Duration::from_secs(POLL), append)
    }

    /// cargo nextest, then with no names the doctests too: the first status that is not 0, and the log's lines
    fn steps(&mut self, cargo: &str, packages: Option<&[String]>, names: &[String], jobs: u32, log: &Path) -> Ran {
        let root = rust_root(&self.test());
        let scope = |list: Option<&[String]>| list.map_or(vec!["--workspace".to_string()], |list| list.iter().flat_map(|p| ["-p".to_string(), p.clone()]).collect());
        let mut nextest: Vec<String> = [cargo, "nextest", "run", "--no-fail-fast", "--test-threads", &jobs.to_string()].map(String::from).to_vec();
        nextest.extend(scope(packages));
        if !names.is_empty() {
            nextest.extend(["-E".to_string(), names.iter().map(|name| nextest_filter(name)).collect::<Vec<_>>().join(" | ")]);
        }
        let ran = self.yielding(log, &root, &nextest, false);
        let Ran::Done { status, .. } = ran else { return ran };
        if !names.is_empty() || status == 127 {
            return ran;
        }
        let libs: Option<Vec<String>> = packages.map(|list| {
            let known = self.packages().unwrap_or_default();
            list.iter().filter(|name| known.iter().any(|pkg| pkg.name == **name && pkg.lib)).cloned().collect()
        });
        let docs = scope(libs.as_deref());
        if docs.is_empty() {
            return ran; // none of its crates has a lib: no doctest to run
        }
        let doctests: Vec<String> = [cargo, "test", "--doc"].map(String::from).into_iter().chain(docs).collect();
        match self.yielding(log, &root, &doctests, true) {
            Ran::Done { status: doc, lines } => Ran::Done { status: if status == 0 { doc } else { status }, lines },
            yielded => yielded,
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
}

impl TestsWorld for Real {
    fn stopped(&mut self) -> bool {
        loops::stopped(&self.ship.q.tools)
    }

    /// The top Pause or the job's own, read as they are: a Stop on top never hides one
    fn paused(&mut self) -> bool {
        let paused = holds::read(&self.ship.q.tools.join("state")).paused;
        paused.contains_key(ALL) || paused.contains_key(&id_of("tests"))
    }

    fn nap(&mut self, seconds: u64) {
        loops::nap(&self.ship.q.tools, seconds);
    }

    /// A read that fails is said once, whether a look or a run found it
    fn holds(&mut self, hold: &mut Hold) -> bool {
        hold.told.clone_from(&self.asked.told);
        let held = macwait::holds(&mut self.ship, hold, "tests: ");
        self.asked.told.clone_from(&hold.told);
        held
    }

    fn mac_waits(&mut self) -> Result<Vec<MacWait>, String> {
        self.ship.mac_waits()
    }

    fn newest_tag(&mut self) -> String {
        quiet_git(&self.ship.q, &self.ship.q.repo, &["fetch", "-q", "--tags", "origin"], self.ship.loud);
        newest_release(&self.ship.q.repo)
    }

    fn commit_of(&mut self, tag: &str) -> String {
        self.ship.git(&["rev-list", "-n1", tag]).stdout.trim().to_string()
    }

    fn tested_tag(&mut self) -> String {
        self.mark(".tested-tag")
    }

    fn tested(&mut self, tag: &str) {
        self.set_mark(".tested-tag", tag);
    }

    fn base(&mut self) -> String {
        self.mark(".changed-since")
    }

    fn counted(&mut self, tag: &str) {
        self.set_mark(".changed-since", tag);
    }

    fn night_ran(&mut self) -> Option<Timestamp> {
        iso(&self.mark(".night-ran"))
    }

    fn night_line(&mut self) -> String {
        jobclock::line_in(&self.mark("sessions.json"), "tests")
    }

    /// This Mac's time, as the runners write one
    fn ran_the_night(&mut self, at: &Zoned) {
        self.set_mark(".night-ran", &at.strftime("%Y-%m-%dT%H:%M:%S").to_string());
    }

    fn hour_ran(&mut self) -> Option<Timestamp> {
        iso(&self.mark(".hour-ran"))
    }

    fn started_the_hour(&mut self, at: Option<&Zoned>) {
        self.set_mark(".hour-ran", &at.map_or(String::new(), |at| at.strftime("%Y-%m-%dT%H:%M:%S").to_string()));
    }

    /// This program's own file: a new build of `prw-dev` is new code
    fn code(&mut self) -> String {
        std::env::current_exe().map_or(String::new(), |program| stamp_of(&program))
    }

    /// Its pane's process ended and the job started in it afresh
    fn again(&mut self) {
        let command = tests_command(&self.ship.q.tools.display().to_string());
        let _ = Command::new("tmux").args(["respawn-pane", "-k", "-t", TESTS, &command]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }

    /// The folder is made at its first use (a new Mac's)
    fn checkout(&mut self, sha: &str) -> String {
        let test = self.test();
        if !test.is_dir() {
            self.ship.git(&["worktree", "add", "-q", "--detach", &test.display().to_string(), sha]);
        }
        let ran = self.ship.q.run(&test, &["checkout", "-q", "--detach", sha], "");
        if ran.ok() {
            return String::new();
        }
        ran.stderr.lines().find(|line| !line.trim().is_empty()).unwrap_or("git checkout failed").to_string()
    }

    fn index_lock(&mut self) -> Option<Lock> {
        gitlock::index_lock(&self.ship.q, &self.test())
    }

    fn unlock(&mut self) {
        gitlock::unlock(&self.ship.q, &self.test());
    }

    fn suite_log(&mut self, sha: &str) -> String {
        self.ship.q.tools.join("sessions").join(format!("suite-{}.log", short(sha))).display().to_string()
    }

    /// Under the cargo lock: one full suite at a time on this Mac (DECISIONS). Only a whole run sweeps the build files: a part
    /// would delete what the rest uses. What killed test processes left in the temp folder goes after every run
    fn run(&mut self, packages: Option<&[String]>, names: &[String], jobs: u32, log: &str) -> Ran {
        let (tools, test, home) = (self.ship.q.tools.clone(), self.test(), self.cargo.clone());
        let _ = Path::new(log).parent().map(fs::create_dir_all);
        let cargo = home.join("bin/cargo");
        if !cargo.exists() {
            let line = format!("{}: not found", cargo.display());
            let _ = fs::write(log, format!("{line}\n"));
            return Ran::Done { status: 127, lines: vec![line] };
        }
        let suite = Regex::new(r"suite-(\w+)").expect("a fixed pattern").captures(log).map_or("a release".to_string(), |found| found[1].to_string());
        let (what, lock) = (format!("tests job run of {suite}"), home.join("prw-test.lock"));
        self.ship.take_lock(&lock, &what, &format!("runs {what}"), Some(Path::new(log)));
        let _free = Free(lock);
        let whole = packages.is_none() && names.is_empty();
        if whole {
            self.swept(targetsweep::stamp(&test));
        }
        let ran = self.steps(&cargo.display().to_string(), packages, names, jobs, Path::new(log));
        if whole {
            self.swept(targetsweep::used(&tools, &test));
        }
        let _ = testsweep::run(&tools, &[test.display().to_string()]);
        ran
    }

    fn seconds(&mut self) -> f64 {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |at| at.as_secs_f64())
    }

    fn slept(&mut self) -> f64 {
        yielding::mac_slept(&self.ship.q.tools.join("state"))
    }

    fn changed_since(&mut self, from: &str, sha: &str) -> Option<Vec<String>> {
        let ran = self.ship.q.run(&self.test(), &["diff", "--name-only", &format!("{from}..{sha}")], "");
        ran.ok().then(|| ran.stdout.lines().filter(|line| !line.is_empty()).map(String::from).collect())
    }

    /// `cargo metadata` in the test checkout; it failing: none, so the whole workspace runs
    fn packages(&mut self) -> Option<Vec<Pkg>> {
        let root = rust_root(&self.test());
        let asked = Command::new(self.cargo.join("bin/cargo")).args(["metadata", "--format-version", "1", "--no-deps"]).current_dir(&root).stdin(Stdio::null()).output().ok()?;
        asked.status.success().then(|| packages_of(&String::from_utf8_lossy(&asked.stdout), &root)).flatten()
    }
}
