// The tests job's world, read and written for real: git in the clone and in the test checkout (the work folder `test`) with its
// index.lock (lock.rs), cargo nextest under the one cargo lock, stopped while a ticket session waits for the Mac (yielding.rs),
// the clocks (slept.rs), the switches in state/, .scanned-tag, the program's own stamp and the job's start again in its tmux pane.
// The bug items' world is bugworld.rs. And the two looks after a run, for real: the SonarWorld and the VendorWorld of `Real`.
// SonarQube's: origin/main's commit, state/sonar-seen.json, the scan (this program's `run sonar-rescan --quiet`, 30 min at most),
// the issues asked of the server through the sonar CLI, the commit messages since the last scan, an issue marked false positive on
// the server, the Tests heading's line in tests-job.json. The bundled files': the list and the files in the release's own
// dashboard/vendor/ (the test checkout), and OSV-Scanner on a lock file in a temp folder (it exits 1 when it finds holes). Twin of
// runner/ts/testsworld.mjs, sonarworld.mjs and vendorworld.mjs, which are gone; tests/testsjobreal.rs.
use super::bugs::BugWorld;
use super::bugworld::Bugs;
use super::item::Item;
use super::lock::Lock;
use super::slept::Slept;
use super::sonarlook::{Scan, Seen, SonarWorld};
use super::state::{JobFile, Step};
use super::suite::Ran;
use super::vendor::{Osv, VendorWorld, Vendored};
use super::yielding::Yielding;
use super::{JobWorld, TestsJob, TestsWorld};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::{pretty, put_beside};
use crate::cmds::limited;
use crate::cmds::sonarcheck::{all_issues, scan_error, Issue};
use crate::cmds::sonarscan::{sonar_api, sonar_cli, sonar_text};
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::testsweep::TestSweep;
use crate::control::holds::{Holds, ALL};
use crate::control::id_of;
use crate::control::runners::{LoopSessions, TESTS};
use crate::error::IoAt;
use crate::loops::cmd::LoopCmd;
use crate::loops::pass::Pass;
use crate::reader::testsjob::newest_release;
use crate::ship::cargo::Cargo;
use crate::ship::macwait::{Hold, MacWait, POLL};
use crate::ship::suite::Suite;
use crate::ship::world::Real as Ship;
use crate::ship::{short, World as _};
use crate::Error;
use jiff::Zoned;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const STARTED: &str = "sonar: started its stopped container"; // what the scan says when it started the server's container
const SCAN_LIMIT: Duration = Duration::from_secs(30 * 60); // a scan that takes longer is stuck (Docker hung): scan failed
const SEEN: &str = "sonar-seen.json";
const OPEN: &str = "/api/issues/search?componentKeys=pr-watch&issueStatuses=OPEN,CONFIRMED";

/// The tests job's world of one tools folder. `cargo`: cargo's own folder, ~/.cargo; `asked`: the failed read of the Mac's waits
/// said last, by a look or during a run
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

    /// No runner: no LANE names it, so no runner's own Pause holds it
    pub fn at(tools: &Path) -> Real {
        Real::on(Ship::at(tools, ""))
    }

    /// The full suite on a release's `sha` for the release cut: a cargo slot held around the checkout and the suite
    /// (`run` takes none: this is its one caller)
    pub fn release_suite(&mut self, sha: &str) -> Suite {
        let what = format!("release suite of {}", short(sha));
        let _slot = self.ship.take_slot(
            &Cargo::slots_in(&self.cargo)[0],
            &what,
            &format!("runs the {what}"),
            None,
        );
        TestsJob::release_suite(self, sha)
    }

    /// The test checkout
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

    /// A sweep of the build files that failed is a line
    fn swept(&mut self, sweep: Result<String, Error>) {
        if let Err(why) = sweep {
            self.say(&format!("  target-sweep: {why}"));
        }
    }

    /// One command of a run into `log`, stopped while a ticket session waits for the Mac
    fn yielding(&mut self, log: &Path, root: &Path, command: &[String], append: bool) -> Ran {
        let (ship, asked) = (&mut self.ship, &mut self.asked);
        Yielding::run(
            log,
            root,
            command,
            &mut || MacWait::waiting(ship, asked),
            Duration::from_secs(POLL),
            append,
        )
    }

    fn steps(&mut self, cargo: &str, names: &[String], jobs: u32, log: &Path) -> Ran {
        let root = Cargo::rust_root(&self.test());
        let mut nextest: Vec<String> = [
            cargo,
            "nextest",
            "run",
            "--no-fail-fast",
            "--test-threads",
            &jobs.to_string(),
            "--workspace",
        ]
        .map(String::from)
        .to_vec();
        if !names.is_empty() {
            nextest.extend([
                "-E".to_string(),
                names
                    .iter()
                    .map(|name| Cargo::nextest_filter(name))
                    .collect::<Vec<_>>()
                    .join(" | "),
            ]);
        }
        let ran = self.yielding(log, &root, &nextest, false);
        let Ran::Done { status, .. } = ran else {
            return ran;
        };
        if !names.is_empty() || status == 127 {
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
        LoopCmd::stopped(&self.ship.q.tools)
    }

    /// The top Pause or the job's own, read as they are: a Stop on top never hides one
    fn paused(&mut self) -> bool {
        let paused = Holds::read(&DevHome::of(&self.ship.q.tools).join("state")).paused;
        paused.contains_key(ALL) || paused.contains_key(&id_of("tests"))
    }

    fn nap(&mut self, seconds: u64) {
        LoopCmd::nap(&self.ship.q.tools, seconds);
    }

    /// A read that fails is said once, whether a look or a run found it
    fn holds(&mut self, hold: &mut Hold) -> bool {
        hold.told.clone_from(&self.asked.told);
        let held = MacWait::holds(&mut self.ship, hold, "tests: ");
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
        newest_release(&self.ship.q.branch.repo)
    }

    fn scanned_tag(&mut self) -> String {
        self.mark(".scanned-tag")
    }

    fn scanned(&mut self, tag: &str) {
        self.set_mark(".scanned-tag", tag);
    }

    /// This program's own file: a new build of `prw-dev` is new code
    fn code(&mut self) -> String {
        std::env::current_exe().map_or(String::new(), |program| Pass::stamp_of(&program))
    }

    /// Its pane's process ended and the job started in it afresh
    fn again(&mut self) {
        let command = LoopSessions::retried(&LoopSessions::tests_command(
            &self.ship.q.tools.display().to_string(),
        )); // the new build may be half written
        let _ = Command::new("tmux")
            .args(["respawn-pane", "-k", "-t", TESTS, &command])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    /// The folder is made at its first use (a new Mac's)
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
        DevHome::of(&self.ship.q.tools)
            .join("sessions")
            .join(format!("suite-{}.log", short(sha)))
            .display()
            .to_string()
    }

    /// Under the cargo lock: one full suite at a time on this Mac (DECISIONS). Only a whole run sweeps the build files: a part
    /// would delete what the rest uses. What killed test processes left in the temp folder goes after every run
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
            self.swept(TargetSweep::stamp(&test));
        }
        let ran = self.steps(&cargo.display().to_string(), names, jobs, Path::new(log));
        if whole {
            self.swept(TargetSweep::used(&tools, &test));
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
}

impl SonarWorld for Real {
    fn main_commit(&mut self) -> String {
        self.ship
            .git(&["rev-parse", "origin/main"])
            .stdout
            .trim()
            .to_string()
    }

    fn seen(&mut self) -> Option<Seen> {
        let kept: Value =
            serde_json::from_str(&fs::read_to_string(self.ship.state(SEEN)).ok()?).ok()?;
        let keys = kept["keys"]
            .as_array()?
            .iter()
            .filter_map(|key| key.as_str().map(String::from))
            .collect();
        let text = |key: &str| kept[key].as_str().unwrap_or("").to_string();
        Some(Seen {
            keys,
            commit: text("commit"),
            at: text("at"),
        })
    }

    /// Never half a file
    fn save_seen(&mut self, seen: &Seen) {
        let _ = put_beside(
            &self.ship.state(SEEN),
            &pretty(&json!({ "keys": seen.keys, "commit": seen.commit, "at": seen.at })),
        );
    }

    /// Exit 3 is skipped: Docker or the server is down. Ended with SIGTERM at the limit (it then revokes its token)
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
            // SAFETY: SIGTERM to the child this call started and still waits for
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        });
        let note = ended.log.contains(STARTED).then(|| STARTED.to_string());
        let said = Some(scan_error(&ended.log)).filter(|said| !said.is_empty());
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
            return vec![]; // `from` is gone from main
        }
        log.stdout
            .split('\0')
            .filter(|message| !message.trim().is_empty())
            .map(String::from)
            .collect()
    }

    /// The comment first: a refused mark then leaves only a comment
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

impl VendorWorld for Real {
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), Error> {
        let dir = self.test().join("dashboard/vendor");
        if !dir.exists() {
            return Ok((vec![], vec![])); // a release with no such folder: nothing to look at
        }
        let list =
            fs::read_to_string(dir.join("VENDORED.json")).at("dashboard/vendor/VENDORED.json")?;
        let listed = serde_json::from_str(&list)
            .map_err(|e| Error::Unread(format!("dashboard/vendor/VENDORED.json: {e}")))?;
        let files = fs::read_dir(&dir).at("dashboard/vendor")?;
        Ok((
            listed,
            files
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect(),
        ))
    }

    fn osv(&mut self, lock: &str) -> Osv {
        let work = std::env::temp_dir().join(format!("osv-{}", std::process::id()));
        let file = work.join("package-lock.json");
        if let Err(why) = fs::create_dir_all(&work).and_then(|()| fs::write(&file, lock)) {
            return Osv::Failed(format!("{}: {why}", file.display()));
        }
        let ran = Command::new("osv-scanner")
            .args(["--format", "json", "-L"])
            .arg(&file)
            .stdin(Stdio::null())
            .output();
        let _ = fs::remove_dir_all(&work);
        match ran {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Osv::Missing,
            Err(e) => Osv::Failed(e.to_string()),
            Ok(out) if matches!(out.status.code(), Some(0 | 1)) => {
                Osv::Json(String::from_utf8_lossy(&out.stdout).to_string())
            }
            Ok(out) => {
                let said = String::from_utf8_lossy(&out.stderr);
                let exit = format!(
                    "exit {}",
                    out.status
                        .code()
                        .map_or("null".to_string(), |code| code.to_string())
                );
                Osv::Failed(
                    said.lines()
                        .find(|line| !line.trim().is_empty())
                        .map_or(exit, String::from),
                )
            }
        }
    }
}
