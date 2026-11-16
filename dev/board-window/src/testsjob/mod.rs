// The tests job, `prw-dev run tests` (tmux pr-watch-tests; the maintainer, 2026-10-06: "tests can be a separate parallel job on the
// release tag or something"): it runs no suite. On each new release tag it runs the bundled files' look (vendor.rs) and SonarQube's
// (sonarlook.rs), once a tag (state/.scanned-tag). The full suite runs in the release cut (ship/suite.rs; `release_suite` here); it
// writes state/tests-job.json and its queue.log lines, so the devboard's Test runs card shows it. A new build of this program: the job
// starts again on it after a look (2026-10-22: a job started on 2026-10-20 still queued its failures after the tests runner shipped).
// The world comes in as a `TestsWorld`; the real one is world.rs, bugworld.rs and lookworld.rs, with gitlock.rs and yielding.rs;
// the command is cmd.rs. Twin of runner/ts/testsloop.ts and checkout.ts, which are gone; tests/testsloop.rs.
pub mod bugs;
pub mod bugworld;
pub mod cmd;
pub mod gitlock;
pub mod lookworld;
pub mod sonarlook;
pub mod state;
pub mod suite;
pub mod vendor;
pub mod world;
pub mod yielding;

use crate::ship::macwait::{Hold, MacWait, POLL};
use crate::loops::batch::BatchItem;
use bugs::{failed_of, BugWorld};
use jiff::Zoned;
use crate::ship::short;
use crate::Error;
use crate::ship::suite::Suite;
use regex::Regex;
use sonarlook::{sonar_look, SonarWorld};
use state::Step;
use std::sync::LazyLock;
use suite::{suite, End, Ran};
use vendor::{vendor_look, VendorWorld};

pub const NAP: u64 = 120; // seconds between two looks
pub const STALE: i64 = 10; // minutes a lock that no git holds must be old before it goes
pub const NEW_CODE: &str = "tests: its code changed: it starts again on the new files";

/// A queue item the job makes: its file's name (queue-add's <name>), its title and its whole text
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub title: String,
    pub text: String,
}

/// An item's file name: `start`, then `words` with each run of other characters than letters and digits as one hyphen
pub fn name_of(start: &str, words: &str) -> String {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^A-Za-z0-9]+").expect("a fixed pattern"));
    format!("{start}-{}", OTHER.replace_all(words, "-"))
}

/// What every part of the job needs: the clock, queue.log and queue-add
pub trait JobWorld {
    fn now(&mut self) -> Zoned;
    /// A queue.log line
    fn say(&mut self, line: &str);
    /// queue-add of the item in that lane: whether it went in, and the add's first line
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String);
}

/// The test checkout's index.lock: its age, and whether a git works in the folder or has the lock open
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lock {
    pub minutes: i64,
    pub held: bool,
}

/// What the job needs of the world besides its parts' own
pub trait TestsWorld: BugWorld + SonarWorld + VendorWorld {
    /// The devboard's Stop
    fn stopped(&mut self) -> bool;
    /// The top Pause, or the job's own
    fn paused(&mut self) -> bool;
    /// A wait that Stop ends early
    fn nap(&mut self, seconds: u64);
    /// True while a ticket session waits for the Mac, its line said once (ship/macwait.rs)
    fn holds(&mut self, hold: &mut Hold) -> bool;
    /// The ticket sessions that wait for the Mac, or why the read failed
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error>;
    /// The newest release tag, vX.Y.Z, fetched first; "" when none
    fn newest_tag(&mut self) -> String;
    /// state/.scanned-tag: the last tag the looks ran on
    fn scanned_tag(&mut self) -> String;
    fn scanned(&mut self, tag: &str);
    /// Its code as one stamp: it changes when the program is built anew
    fn code(&mut self) -> String;
    /// The job started again on the new program, in its own pane
    fn again(&mut self);
    /// The test checkout at `sha`: "" when done, else what git said
    fn checkout(&mut self, sha: &str) -> String;
    /// The test checkout's index.lock; none when there is none
    fn index_lock(&mut self) -> Option<Lock>;
    fn unlock(&mut self);
    /// Where a suite's log goes: sessions/suite-<sha7>.log
    fn suite_log(&mut self, sha: &str) -> String;
    /// cargo nextest run on the workspace, or just the tests `names` (with none: all), `jobs` threads, into `log`
    fn run(&mut self, names: &[String], jobs: u32, log: &str) -> Ran;
    /// The clock, in seconds
    fn seconds(&mut self) -> f64;
    /// Seconds this Mac has slept since it started, dark wake too
    fn slept(&mut self) -> f64;
}

/// What the job does after one look
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Stopped, // Stop: the job ends
    Nap,
    Hold, // a ticket session waits for the Mac: no look starts (the maintainer, 2026-10-21)
}

/// The test checkout at `sha`, the commit of release `tag`: "" when done, else what git said. A checkout that an index.lock
/// stops, when no git holds the lock and it is older than 10 min, removes it and tries once more: a git that was killed left it
/// (2026-10-09: one left at 04:47, during a suite, kept v1.126.0 from being tested)
pub fn checkout(w: &mut dyn TestsWorld, sha: &str, tag: &str) -> String {
    let git = w.checkout(sha);
    if !git.contains("index.lock") {
        return git;
    }
    let Some(lock) = w.index_lock().filter(|lock| !lock.held && lock.minutes >= STALE) else { return git };
    w.unlock();
    w.say(&format!("tests {tag}: removed an index.lock of {} min in ../pr-watch-work/test that no git held", lock.minutes));
    w.checkout(sha)
}

/// The looks of a new tag, once it is counted, so they never repeat. The bundled files' look is quick and needs no
/// Mac. A ticket session that waits for the Mac skips SonarQube's: the next release scans
fn scan(w: &mut dyn TestsWorld, tag: &str) {
    vendor_look(w, tag);
    if w.mac_waits().unwrap_or_default().is_empty() {
        sonar_look(w, tag);
    }
}

/// One look: the looks of a tag not scanned yet. `hold`: the hold's line said last. A look writes no state, so it never hides a
/// release suite that runs (its own step is in state/tests-job.json)
pub fn tests_look(w: &mut dyn TestsWorld, hold: &mut Hold) -> Look {
    if w.stopped() {
        w.tests_job(Step::Off, "", ""); // a suite that runs finished first
        w.say("tests: stopped by you");
        return Look::Stopped;
    }
    let tag = w.newest_tag();
    if tag.is_empty() || tag == w.scanned_tag() || w.paused() {
        return Look::Nap;
    }
    if w.holds(hold) {
        return Look::Hold; // a ticket session waits: the looks wait too
    }
    w.scanned(&tag); // first: a look that fails never runs again on the same tag
    scan(w, &tag);
    Look::Nap
}

/// The tests job, until Stop, or until its code changed (it starts again on the new program)
pub fn tests_job(w: &mut dyn TestsWorld) {
    let mut hold = Hold::default();
    let code = w.code();
    loop {
        let next = tests_look(w, &mut hold);
        if next == Look::Stopped {
            return;
        }
        if w.code() != code {
            w.say(NEW_CODE); // between two looks: never mid-run
            return w.again();
        }
        match next {
            Look::Nap => w.nap(NAP),
            Look::Hold => w.nap(POLL),
            _ => {}
        }
    }
}

/// The full suite on a release's `sha`, checked out first, for the release cut (ship/release.rs). It writes the job's state and
/// queue.log lines under the tag `main <sha7>`, for the Test runs card. A checkout that fails, a Mac that slept and a ticket
/// session that waits stop it: no result
pub fn release_suite(w: &mut dyn TestsWorld, sha: &str) -> Suite {
    let tag = format!("main {}", short(sha));
    let git = checkout(w, sha, &tag);
    if !git.is_empty() {
        w.say(&format!("tests {tag}: no checkout: {git}"));
        w.tests_job(Step::Idle, "", "");
        return Suite::Stopped(format!("no checkout: {git}"));
    }
    w.say(&format!("tests {tag}: the full suite, for the release"));
    w.tests_job(Step::Running, &tag, "nightly");
    let ran = suite(w, sha);
    match ran.end {
        End::Passed => {
            w.say(&format!("tests {tag}: passed"));
            w.tests_job(Step::Passed, &tag, "");
            Suite::Green
        }
        End::Failed => {
            let tests: Vec<String> = ran.failed.iter().map(|line| failed_of(line).test).collect();
            if !tests.is_empty() && tests.iter().all(|t| BatchItem::is_page_test(t)) {
                tests.iter().for_each(|t| w.tests_job(Step::Pages, &tag, t)); // only page tests: parked, the release goes
            } else {
                w.tests_job(Step::Failed, &tag, "");
            }
            w.say(&format!("tests {tag}: failed"));
            Suite::Red { log: ran.log, failed: ran.failed }
        }
        End::Slept => {
            w.tests_job(Step::Idle, "", "");
            Suite::Stopped("the Mac slept during it".to_string())
        }
        End::Yielded => {
            w.say(&format!("tests {tag}: yielded: {}", MacWait::who_waits(&ran.yielded)));
            w.tests_job(Step::Idle, "", "");
            Suite::Stopped(MacWait::who_waits(&ran.yielded))
        }
    }
}
