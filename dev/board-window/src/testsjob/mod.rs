pub mod actions;
pub mod bugs;
pub mod bugworld;
pub mod item;
pub mod lock;
pub mod slept;
pub mod sonarlook;
pub mod state;
pub mod suite;
pub mod systems;
pub mod world;
pub mod yielding;

use crate::diskfull::DiskFull;
use crate::loops::batch::BatchItem;
use crate::loops::cmd::UntilStop;
use crate::ship::macwait::{Hold, MacWait, POLL};
use crate::ship::short;
use crate::ship::suite::Suite;
use crate::standing::{self, Stage, Standing, Stop, WaitWhy};
use crate::Error;
use actions::{ActionsRun, ActionsSuite};
use bugs::{BugWorld, Failed, Found};
use item::Item;
use jiff::tz::TimeZone;
use jiff::{ToSpan, Zoned};
use lock::Lock;
use sonarlook::{SonarLook, SonarWorld};
use state::Step;
use std::path::Path;
use suite::{End, Ran, SuiteEnd};
use systems::{SystemsReport, SystemsWorld};
use world::Real;

pub const NAP: u64 = 120;
pub const STALE: i64 = 10;
const NIGHT_ENDS_BY_UTC: i64 = 9;
pub const NEW_CODE: &str = "tests: its code changed: it starts again on the new files";

pub trait JobWorld {
    fn now(&mut self) -> Zoned;
    fn say(&mut self, line: &str);
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String);
}

pub trait TestsWorld: BugWorld + SonarWorld + SystemsWorld {
    fn stopped(&mut self) -> bool;
    fn paused(&mut self) -> bool;
    fn nap(&mut self, seconds: u64);
    fn holds(&mut self, hold: &mut Hold) -> bool;
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error>;
    fn newest_tag(&mut self) -> String;
    fn scanned_tag(&mut self) -> String;
    fn scanned(&mut self, tag: &str);
    fn code(&mut self) -> String;
    fn again(&mut self);
    fn checkout(&mut self, sha: &str) -> String;
    fn index_lock(&mut self) -> Option<Lock>;
    fn unlock(&mut self);
    fn suite_log(&mut self, sha: &str) -> String;
    fn run(&mut self, names: &[String], jobs: u32, log: &str) -> Ran;
    fn seconds(&mut self) -> f64;
    fn slept(&mut self) -> f64;
    fn disk_free(&mut self) -> f64 {
        DiskFull::main_free_gb()
    }
    fn has_actions(&mut self) -> bool {
        false
    }
    fn actions_suite(&mut self, _sha: &str) -> ActionsSuite {
        ActionsSuite::Unavailable("no actions".to_string())
    }
    fn latest_actions_run(&mut self) -> Result<Option<ActionsRun>, Error> {
        Ok(None)
    }
    fn seen_actions_run(&mut self) -> String {
        String::new()
    }
    fn mark_actions_run(&mut self, _id: &str) {}
    fn say_once(&mut self, line: &str);
    fn suite_runs(&mut self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Stopped,
    Nap,
    Hold,
}

pub struct TestsJob;

impl TestsJob {
    pub fn main(tools: &Path) -> i32 {
        let _guard = standing::start_worker(tools, "tests");
        let rest = |w: &mut Real| {
            w.nap(NAP);
            w.stopped()
        };
        UntilStop {
            failed: "  the tests job failed in prw-dev",
            bye: "tests: stopped by you",
        }
        .run(|| Real::at(tools), |w| Self::run(w), JobWorld::say, rest)
    }

    pub fn run(w: &mut dyn TestsWorld) {
        let mut hold = Hold::default();
        let code = w.code();
        loop {
            let next = Self::look(w, &mut hold);
            if next == Look::Stopped {
                return;
            }
            if w.code() != code {
                standing::update_current(|s, now| s.set_stop(Stop::Restart, now));
                w.say(NEW_CODE);
                return w.again();
            }
            match next {
                Look::Nap => w.nap(NAP),
                Look::Hold => w.nap(POLL),
                Look::Stopped => {}
            }
        }
    }

    pub fn look(w: &mut dyn TestsWorld, hold: &mut Hold) -> Look {
        if w.stopped() {
            standing::update_current(|s, now| s.set_stop(Stop::ByYou, now));
            w.tests_job(Step::Off, "", "");
            w.say("tests: stopped by you");
            return Look::Stopped;
        }
        if w.paused() {
            standing::update_current(|s, now| s.set_wait(WaitWhy::Paused, None, now));
            return Look::Nap;
        }
        if !w.suite_runs() {
            Self::read_actions(w);
        }
        let tag = w.newest_tag();
        if tag.is_empty() || tag == w.scanned_tag() {
            standing::update_current(|s, now| s.set_stage(Stage::Idle, "", now));
            return Look::Nap;
        }
        if w.holds(hold) {
            standing::update_current(|s, now| s.set_wait(WaitWhy::Hold, None, now));
            return Look::Hold;
        }
        w.scanned(&tag);
        standing::update_current(|s, now| s.set_stage(Stage::Suite, &tag, now));
        Self::scan(w, &tag);
        standing::update_current(|s, now| s.set_stage(Stage::Idle, "", now));
        Look::Nap
    }

    pub fn checkout(w: &mut dyn TestsWorld, sha: &str, tag: &str) -> String {
        let git = w.checkout(sha);
        if !git.contains("index.lock") {
            return git;
        }
        let Some(lock) = w
            .index_lock()
            .filter(|lock| !lock.held && lock.minutes >= STALE)
        else {
            return git;
        };
        w.unlock();
        w.say(&format!("tests {tag}: removed an index.lock of {} min in ../pr-watch-work/test that no git held", lock.minutes));
        w.checkout(sha)
    }

    pub fn test_passes(w: &mut dyn TestsWorld, sha: &str, tests: &[String]) -> bool {
        let tag = format!("main {}", short(sha));
        if !Self::checkout(w, sha, &tag).is_empty() {
            return false;
        }
        let log = w.suite_log(sha);
        matches!(
            w.run(tests, suite::JOBS, &log),
            suite::Ran::Done { status: 0, .. }
        )
    }

    pub fn release_suite(w: &mut dyn TestsWorld, sha: &str) -> Suite {
        Self::try_actions_suite(w, sha).unwrap_or_else(|| Self::local_release_suite(w, sha))
    }

    fn enter_suite(tag: &str) -> Option<Stage> {
        let prev = standing::current_path()
            .and_then(|p| Standing::read(&p))
            .map(|s| s.stage);
        standing::update_current(|s, now| s.set_stage(Stage::Suite, tag, now));
        prev
    }

    fn leave_suite(prev: Option<Stage>) {
        let next = if prev == Some(Stage::Release) {
            Stage::Release
        } else {
            Stage::Idle
        };
        standing::update_current(|s, now| s.set_stage(next, "", now));
    }

    pub fn try_actions_suite(w: &mut dyn TestsWorld, sha: &str) -> Option<Suite> {
        if !w.has_actions() {
            return None;
        }
        let build = short(sha);
        let tag = format!("main {build}");
        w.say(&format!(
            "tests {tag}: the full suite, for the release (GitHub Actions)"
        ));
        w.tests_job(Step::Running, &tag, "nightly");
        let prev = Self::enter_suite(&tag);
        let suite = w.actions_suite(sha);
        Self::leave_suite(prev);
        match suite {
            ActionsSuite::Passed { tests, .. } => {
                w.say(&format!(
                    "  suite {build}: ALL CHECKS PASSED (Ran {tests} tests)"
                ));
                w.say(&format!("tests {tag}: passed"));
                w.tests_job(Step::Passed, &tag, "");
                Some(Suite::Green)
            }
            ActionsSuite::Failed { failed, log } => {
                Self::record_failed_suite(w, &tag, &failed);
                w.say(&format!("tests {tag}: failed"));
                Some(Suite::Red {
                    log,
                    failed,
                    found: Found::OneRun,
                })
            }
            ActionsSuite::Stopped => {
                w.say(&format!("tests {tag}: stopped by you"));
                w.tests_job(Step::Idle, "", "");
                Some(Suite::Stopped("stopped by you".to_string()))
            }
            ActionsSuite::Unavailable(why) => {
                w.say(&format!(
                    "tests {tag}: GitHub Actions unavailable ({why}), falling back to this Mac"
                ));
                w.tests_job(Step::Idle, "", "");
                None
            }
        }
    }

    pub fn local_release_suite(w: &mut dyn TestsWorld, sha: &str) -> Suite {
        let tag = format!("main {}", short(sha));
        let git = Self::checkout(w, sha, &tag);
        if !git.is_empty() {
            w.say(&format!("tests {tag}: no checkout: {git}"));
            w.tests_job(Step::Idle, "", "");
            return Suite::Stopped(format!("no checkout: {git}"));
        }
        w.say(&format!("tests {tag}: the full suite, for the release"));
        w.tests_job(Step::Running, &tag, "nightly");
        let prev = Self::enter_suite(&tag);
        let ran = SuiteEnd::run(w, sha);
        Self::leave_suite(prev);
        match ran.end {
            End::Passed => {
                w.say(&format!("tests {tag}: passed"));
                w.tests_job(Step::Passed, &tag, "");
                Suite::Green
            }
            End::Failed => {
                Self::record_failed_suite(w, &tag, &ran.failed);
                w.say(&format!("tests {tag}: failed"));
                Suite::Red {
                    log: ran.log,
                    failed: ran.failed,
                    found: Found::RerunRed,
                }
            }
            End::Slept => {
                w.say(&format!("tests {tag}: the Mac slept"));
                w.tests_job(Step::Idle, "", "");
                Suite::Stopped("the Mac slept during it".to_string())
            }
            End::DiskFull => {
                let full = DiskFull::words(w.disk_free());
                w.say(&format!("tests {tag}: {full}"));
                w.tests_job(Step::Idle, "", "");
                Suite::Stopped(full)
            }
            End::Yielded => {
                w.say(&format!(
                    "tests {tag}: yielded: {}",
                    MacWait::who_waits(&ran.yielded)
                ));
                w.tests_job(Step::Idle, "", "");
                Suite::Yielded(MacWait::who_waits(&ran.yielded))
            }
        }
    }

    fn record_failed_suite(w: &mut dyn TestsWorld, tag: &str, failed: &[String]) {
        let tests: Vec<String> = failed.iter().map(|line| Failed::of(line).test).collect();
        if !tests.is_empty() && tests.iter().all(|t| BatchItem::is_page_test(t)) {
            for t in &tests {
                w.tests_job(Step::Pages, tag, t);
            }
        } else {
            w.tests_job(Step::Failed, tag, "");
        }
    }

    fn read_actions(w: &mut dyn TestsWorld) {
        let run = match w.latest_actions_run() {
            Ok(Some(run)) => run,
            Ok(None) => return,
            Err(why) => {
                let day = w.now().date();
                return w.say_once(&format!("tests {day}: {why}"));
            }
        };
        Self::say_missing_night(w, &run);
        if run.id.is_empty() || run.id == w.seen_actions_run() {
            return;
        }
        Self::tell_night(w, &run);
        w.mark_actions_run(&run.id);
    }

    fn say_missing_night(w: &mut dyn TestsWorld, run: &ActionsRun) {
        let utc = w.now().with_time_zone(TimeZone::UTC);
        let due = utc.saturating_sub(NIGHT_ENDS_BY_UTC.hours()).date();
        if run.night < due {
            w.say_once(&format!(
                "tests: no nightly run of {due} has ended at GitHub by 0{NIGHT_ENDS_BY_UTC}:00 UTC, the last is of {}",
                run.night
            ));
        }
    }

    fn tell_night(w: &mut dyn TestsWorld, run: &ActionsRun) {
        SystemsReport::tell(w, run);
        let tag = format!("main {}", short(&run.sha));
        if run.incomplete {
            w.say(&format!(
                "tests {tag}: macOS did not complete on GitHub Actions: skipped"
            ));
            return;
        }
        w.tests_job(Step::Running, &tag, "nightly");
        if run.passed {
            let count = run
                .tests
                .map_or(String::new(), |n| format!(" (Ran {n} tests)"));
            w.say(&format!(
                "tests {tag}: macOS passed on GitHub Actions{count}"
            ));
            w.tests_job(Step::Passed, &tag, "");
        } else {
            w.say(&format!(
                "tests {tag}: macOS failed on GitHub Actions ({})",
                run.failed.len()
            ));
            if run.failed.is_empty() {
                w.tests_job(Step::Failed, &tag, "");
            } else {
                Self::record_failed_suite(w, &tag, &run.failed);
                Failed::queue_bugs(w, &tag, &run.sha, &run.log, &run.failed, Found::OneRun);
            }
        }
    }

    fn scan(w: &mut dyn TestsWorld, tag: &str) {
        if w.mac_waits().unwrap_or_default().is_empty() {
            SonarLook::run(w, tag);
        }
    }
}
