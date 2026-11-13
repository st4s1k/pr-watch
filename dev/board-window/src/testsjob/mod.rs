// The tests job, `prw-dev run tests` (tmux pr-watch-tests; the maintainer, 2026-10-06: "tests can be a separate parallel job on the
// release tag or something, and you can add bugfixes to the queue later"): each new release tag tested beside the builds, one at
// a time (a newer tag waits; the tags in between are covered by it): the full suite; what still fails in the rerun becomes an S · bug item (bugs.rs). A release that
// cannot be checked out stays untested: the next look tries again. A new build of this program: the job starts again on it after
// the look, so a run under way finishes first (2026-10-22: a job started on 2026-10-20 still queued its failures in the Bugs after
// the tests runner shipped). Its state is in state/tests-job.json, for the devboard (state.rs). After a run come the bundled
// files' look (vendor.rs) and SonarQube's (sonarlook.rs). The world comes in as a `TestsWorld`; the real one is world.rs,
// bugworld.rs and lookworld.rs, with gitlock.rs and yielding.rs; the command is cmd.rs. Twin of runner/ts/testsloop.ts and checkout.ts, which are gone; tests/testsloop.rs.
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

use crate::ship::macwait::{who_waits, Hold, MacWait, POLL};
use bugs::{queue_bugs, BugWorld};
use jiff::{Timestamp, Zoned};
use crate::reader::jobclock;
use crate::ship::short;
use crate::ship::suite::Suite;
use regex::Regex;
use sonarlook::{sonar_look, SonarWorld};
use state::Step;
use std::collections::BTreeSet;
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
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, String>;
    /// The newest release tag, vX.Y.Z, fetched first; "" when none
    fn newest_tag(&mut self) -> String;
    fn commit_of(&mut self, tag: &str) -> String;
    /// state/.tested-tag: the last tag tested
    fn tested_tag(&mut self) -> String;
    fn tested(&mut self, tag: &str);
    /// state/.night-ran: when the last night's run ended
    fn night_ran(&mut self) -> Option<Timestamp>;
    fn ran_the_night(&mut self, at: &Zoned);
    /// state/.hour-ran: when the last run started (a release's or the night's), so a release is tested at most once an hour
    fn hour_ran(&mut self) -> Option<Timestamp>;
    /// none: the run did not count, so the same release may run again at once
    fn started_the_hour(&mut self, at: Option<&Zoned>);
    /// The cron line of the night's run (state/sessions.json `tests.when`, 02:00 each day till set); Off is an empty line
    fn night_line(&mut self) -> String {
        jobclock::default_line("tests").into()
    }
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
    Again,   // the Mac slept through the run: the same tag at once
    Nap,
    Hold, // a ticket session waits for the Mac: no run starts, and one that went was stopped (the maintainer, 2026-10-21)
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

/// The looks after a run, once the release is counted, so they never hold one. The bundled files' look is quick and needs no
/// Mac. A ticket session that waits for the Mac skips SonarQube's: the next release scans
fn scan(w: &mut dyn TestsWorld, tag: &str) {
    vendor_look(w, tag);
    if w.mac_waits().unwrap_or_default().is_empty() {
        sonar_look(w, tag);
    }
}

/// One look. `told`: the tags it said "no checkout" of already, once each; `hold`: the hold's line said last
pub fn tests_look(w: &mut dyn TestsWorld, told: &mut BTreeSet<String>, hold: &mut Hold) -> Look {
    if w.stopped() {
        w.tests_job(Step::Off, "", ""); // a suite that runs finished first
        w.say("tests: stopped by you");
        return Look::Stopped;
    }
    let tag = w.newest_tag();
    let now = w.now();
    let night = !tag.is_empty() && jobclock::due(&w.night_line(), w.night_ran(), &now); // the night's run: on the newest release, tested or not
    if tag.is_empty() || (tag == w.tested_tag() && !night) {
        w.tests_job(Step::Idle, "", "");
        return Look::Nap;
    }
    if !night && !hour_due(&now, w.hour_ran()) {
        if told.insert(format!("hour {tag}")) {
            w.say(&format!("tests {tag}: waits, a run started within the hour")); // once a tag
        }
        w.tests_job(Step::Idle, "", "");
        return Look::Nap;
    }
    if w.paused() {
        w.tests_job(Step::Paused, &tag, ""); // a new suite waits for Resume
        return Look::Nap;
    }
    if w.holds(hold) {
        w.tests_job(Step::Idle, "", ""); // a run is due: it waits for the ticket session
        return Look::Hold;
    }
    let sha = w.commit_of(&tag);
    let git = checkout(w, &sha, &tag);
    if !git.is_empty() {
        if told.insert(tag.clone()) {
            w.say(&format!("tests {tag}: no checkout, trying again: {git}")); // once a tag: the board's reader ends a run at it
        }
        w.tests_job(Step::Idle, "", ""); // .tested-tag stays: the next look tries again
        return Look::Nap;
    }
    told.remove(&tag); // checked out: a later failure is said again
    w.say(&format!("tests {tag}: the full suite, beside the builds"));
    w.tests_job(Step::Running, &tag, "nightly");
    let started = w.now();
    w.started_the_hour(Some(&started)); // when it starts, so a long run does not stack
    let ran = suite(w, &sha);
    match ran.end {
        End::Slept => {
            w.started_the_hour(None);
            return Look::Again; // no bugs from that run
        }
        End::Yielded => {
            w.started_the_hour(None);
            w.say(&format!("tests {tag}: yielded: {}; this release runs again after", who_waits(&ran.yielded)));
            w.tests_job(Step::Idle, "", ""); // untested: the same tag again after
            return Look::Hold;
        }
        End::Passed | End::Failed => {}
    }
    w.tested(&tag); // first: a step after it that fails never runs the suite again
    if night {
        let at = w.now();
        w.ran_the_night(&at);
    }
    if ran.end == End::Passed {
        w.say(&format!("tests {tag}: passed"));
        w.tests_job(Step::Passed, &tag, "");
    } else {
        w.tests_job(Step::Failed, &tag, "");
        queue_bugs(w, &tag, &ran.log, &ran.failed);
    }
    scan(w, &tag);
    Look::Nap
}

/// The tests job, until Stop, or until its code changed (it starts again on the new program)
pub fn tests_job(w: &mut dyn TestsWorld) {
    let (mut told, mut hold) = (BTreeSet::new(), Hold::default());
    let code = w.code();
    loop {
        let next = tests_look(w, &mut told, &mut hold);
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

/// True when no tests run started in the last hour (the maintainer, 2026-11-10: "Hourly (Recommended)"); none ever: due
pub fn hour_due(now: &Zoned, last_started: Option<Timestamp>) -> bool {
    last_started.is_none_or(|at| now.timestamp().as_second() - at.as_second() >= 3600)
}

/// The full suite on a release's `sha`, checked out first, for the release cut (ship/release.rs): the tests job's own runs
/// say the same in `tests_look`. A checkout that fails, a Mac that slept and a ticket session that waits stop it: no result
pub fn release_suite(w: &mut dyn TestsWorld, sha: &str) -> Suite {
    let git = checkout(w, sha, &short(sha));
    if !git.is_empty() {
        return Suite::Stopped(format!("no checkout: {git}"));
    }
    let ran = suite(w, sha);
    match ran.end {
        End::Passed => Suite::Green,
        End::Failed => Suite::Red { log: ran.log, failed: ran.failed },
        End::Slept => Suite::Stopped("the Mac slept during it".to_string()),
        End::Yielded => Suite::Stopped(who_waits(&ran.yielded)),
    }
}
