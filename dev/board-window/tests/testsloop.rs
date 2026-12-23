use crate::common::serve_http;
use crate::queueworld;
use jiff::civil::{date, Date};
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::cmds::brokentests::{Bad, Broken};
use prw_dev::cmds::sonarissues::Issue;
use prw_dev::githubrun::{Step as ActionsStep, COPY};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::macwait::{Hold, MacWait};
use prw_dev::ship::suite::Suite;
use prw_dev::ship::world::Real as Ship;
use prw_dev::testsjob::actions::{
    ActionsClient, ActionsJob, ActionsResult, ActionsRun, ActionsSuite, RELEASE_BRANCH, WORKFLOW,
};
use prw_dev::testsjob::bugs::{BugWorld, Found, ONE_RUN, RERAN_RED};
use prw_dev::testsjob::item::Item;
use prw_dev::testsjob::lock::Lock;
use prw_dev::testsjob::sonarlook::{Scan, Seen, SonarWorld};
use prw_dev::testsjob::state::{JobFile, Step};
use prw_dev::testsjob::suite::Ran;
use prw_dev::testsjob::systems::{Answer, OpenBug, System, SystemAnswer, SystemsWorld};
use prw_dev::testsjob::{JobWorld, Look, TestsJob, TestsWorld, NEW_CODE};
use prw_dev::Error;
use serde_json::json;
use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const SHA: &str = "abc1234def5678";
const LOG: &str = "/t/sessions/suite-abc1234.log";
const SYSTEMS_LOG: &str = "/t/sessions/systems-abc1234-2026-10-07.log";
const NIGHT: Date = date(2026, 10, 7);
const FAILS: &str = "        FAIL [   0.9s] ( 3/9) prw::testsuite status::the_x\n--- STDERR ---\nthread 'status::the_x' panicked at src/a.rs:1:1:\nleft is not right\n     Summary [ 1.0s] 9 tests run: 8 passed, 1 failed";

const PAGE_FAILS: &str = "        FAIL [   0.9s] ( 3/9) ticket-workflow::testsuite chrome::ui_kit::the_ui_kit_renders_clean_in_every_theme\n--- STDERR ---\nthread 'the_ui_kit' panicked at src/a.rs:1:1:\nleft is not right\n     Summary [ 1.0s] 9 tests run: 8 passed, 1 failed";

fn at(day: i8, h: i8, m: i8) -> Zoned {
    date(2026, 10, day)
        .at(h, m, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}

fn done(status: i32, text: &str) -> Ran {
    Ran::Done {
        status,
        lines: text.lines().map(String::from).collect(),
    }
}

fn wait() -> MacWait {
    MacWait {
        pid: 7,
        since: None,
        folder: "/w/PRJ-1".into(),
        key: Some("PRJ-1".into()),
    }
}

struct Made {
    now: Zoned,
    tag: String,
    scanned: String,
    stopped: bool,
    paused: bool,
    waits: Vec<MacWait>,
    later: Vec<MacWait>,
    stop_at: usize,
    checkouts: VecDeque<String>,
    lock: Option<Lock>,
    runs: VecDeque<Ran>,
    sleeps: VecDeque<f64>,
    codes: VecDeque<String>,
    queue: String,
    said: Vec<String>,
    calls: Vec<String>,
    actions_suite_result: Option<ActionsSuite>,
    actions_run: Option<ActionsRun>,
    unread_run: Option<String>,
    said_once: String,
    seen_actions: String,
    suite_runs: bool,
}

fn made() -> Made {
    Made {
        now: at(7, 14, 41),
        tag: "v1.2.3".into(),
        scanned: "v1.2.2".into(),
        stopped: false,
        paused: false,
        waits: vec![],
        later: vec![],
        stop_at: 0,
        checkouts: VecDeque::new(),
        lock: None,
        runs: VecDeque::new(),
        sleeps: VecDeque::new(),
        codes: VecDeque::new(),
        queue: String::new(),
        said: vec![],
        calls: vec![],
        actions_suite_result: None,
        actions_run: None,
        unread_run: None,
        said_once: String::new(),
        seen_actions: String::new(),
        suite_runs: false,
    }
}

impl Made {
    fn look(&mut self) -> Look {
        TestsJob::look(self, &mut Hold::default())
    }
    fn did(&self, start: &str) -> Vec<&str> {
        self.calls
            .iter()
            .filter(|call| call.starts_with(start))
            .map(String::as_str)
            .collect()
    }
}

impl JobWorld for Made {
    fn now(&mut self) -> Zoned {
        self.now.clone()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String) {
        self.calls.push(format!("add {} {lane}", item.name));
        self.calls.push(format!("text {}", item.text));
        (true, "tests place 1 of 1".to_string())
    }
}

impl BugWorld for Made {
    fn queue(&mut self) -> String {
        self.queue.clone()
    }
    fn tests_job(&mut self, step: Step, tag: &str, detail: &str) {
        self.calls.push(
            format!("state {} {tag} {detail}", step.as_str())
                .trim_end()
                .to_string(),
        );
    }
    fn flaky_log(&mut self) -> String {
        String::new()
    }
    fn flaky(&mut self, line: &str) {
        self.calls.push(format!("flaky {}", line.trim()));
    }
    fn fixed_after(&mut self, _test: &str, _run: &str) -> Option<String> {
        None
    }
}

impl SonarWorld for Made {
    fn main_commit(&mut self) -> String {
        self.calls.push("sonar".to_string());
        "m1".to_string()
    }
    fn seen(&mut self) -> Result<Option<Seen>, Error> {
        Ok(Some(Seen {
            keys: vec![],
            commit: "m1".into(),
            at: String::new(),
        }))
    }
    fn save_seen(&mut self, _: &Seen) {}
    fn scan(&mut self) -> Scan {
        unreachable!("the same main is not scanned")
    }
    fn issues(&mut self) -> Result<Vec<Issue>, Error> {
        Ok(vec![])
    }
    fn maintainability(&mut self) -> Result<u64, Error> {
        Ok(0)
    }
    fn messages(&mut self, _: &str, _: &str) -> Vec<String> {
        vec![]
    }
    fn mark_false(&mut self, _: &str, _: &str) -> Result<(), Error> {
        Ok(())
    }
    fn sonar_line(&mut self, _: &str) {}
}

fn systems_log(w: &queueworld::World, sha: &str) -> String {
    let name = format!("systems-{}-{NIGHT}.log", &sha[..7]);
    w.tmp.join(name).display().to_string()
}

impl SystemsWorld for Made {
    fn listed(&mut self, _: System) -> Result<Vec<String>, Error> {
        Ok(vec![])
    }
    fn list(&mut self, system: System, names: &[String]) {
        self.calls
            .push(format!("list {} {}", system.name(), names.join(",")));
    }
    fn list_path(&mut self, _: System) -> String {
        String::new()
    }
    fn topic_open(&mut self, _: &str) -> bool {
        false
    }
    fn open_topic(&mut self, _: &str, _: &str, _: &str) -> (bool, String) {
        unreachable!("no night here has more than ten new tests")
    }
    fn open_bugs(&mut self) -> Vec<OpenBug> {
        vec![]
    }
}

fn night(windows: Answer, linux: Answer, macos: Answer) -> Vec<SystemAnswer> {
    [
        (System::Windows, windows),
        (System::Linux, linux),
        (System::Macos, macos),
    ]
    .into_iter()
    .map(|(system, answer)| SystemAnswer { system, answer })
    .collect()
}

impl TestsWorld for Made {
    fn stopped(&mut self) -> bool {
        self.stopped
    }
    fn paused(&mut self) -> bool {
        self.paused
    }
    fn nap(&mut self, seconds: u64) {
        self.calls.push(format!("nap {seconds}"));
        self.stopped = self.stop_at > 0 && self.did("nap").len() >= self.stop_at;
    }
    fn holds(&mut self, _: &mut Hold) -> bool {
        !self.waits.is_empty()
    }
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error> {
        Ok(self.later.clone())
    }
    fn newest_tag(&mut self) -> String {
        self.tag.clone()
    }
    fn scanned_tag(&mut self) -> String {
        self.scanned.clone()
    }
    fn scanned(&mut self, tag: &str) {
        self.calls.push(format!("scanned {tag}"));
        self.scanned = tag.to_string();
    }
    fn code(&mut self) -> String {
        if self.codes.len() > 1 {
            self.codes.pop_front().unwrap()
        } else {
            self.codes.front().cloned().unwrap_or_default()
        }
    }
    fn again(&mut self) {
        self.calls.push("again".to_string());
    }
    fn checkout(&mut self, sha: &str) -> String {
        self.calls.push(format!("checkout {sha}"));
        self.checkouts.pop_front().unwrap_or_default()
    }
    fn index_lock(&mut self) -> Option<Lock> {
        self.lock.take()
    }
    fn unlock(&mut self) {
        self.calls.push("unlock".to_string());
    }
    fn suite_log(&mut self, _: &str) -> String {
        LOG.to_string()
    }
    fn run(&mut self, names: &[String], jobs: u32, log: &str) -> Ran {
        self.calls
            .push(format!("run workspace [{}] {jobs} {log}", names.join(",")));
        self.runs
            .pop_front()
            .unwrap_or_else(|| done(0, "     Summary [ 1.0s] 9 tests run: 9 passed"))
    }
    fn seconds(&mut self) -> f64 {
        0.0
    }
    fn slept(&mut self) -> f64 {
        self.sleeps.pop_front().unwrap_or(0.0)
    }
    fn has_actions(&mut self) -> bool {
        self.actions_suite_result.is_some()
    }
    fn actions_suite(&mut self, sha: &str) -> ActionsSuite {
        self.calls.push(format!("actions_suite {sha}"));
        self.actions_suite_result
            .clone()
            .unwrap_or_else(|| ActionsSuite::Unavailable("no actions".to_string()))
    }
    fn latest_actions_run(&mut self) -> Result<Option<ActionsRun>, Error> {
        match &self.unread_run {
            Some(why) => Err(Error::Unread(why.clone())),
            None => Ok(self.actions_run.clone()),
        }
    }
    fn say_once(&mut self, line: &str) {
        if self.said_once != line {
            self.said_once = line.to_string();
            self.say(line);
        }
    }
    fn seen_actions_run(&mut self) -> String {
        self.seen_actions.clone()
    }
    fn mark_actions_run(&mut self, id: &str) {
        self.calls.push(format!("mark_actions {id}"));
        self.seen_actions = id.to_string();
    }
    fn suite_runs(&mut self) -> bool {
        self.suite_runs
    }
}

#[test]
fn the_tests_job_runs_no_suite_of_its_own() {
    let mut w = made();
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, ["scanned v1.2.3", "sonar"]);
    assert!(w.did("run").is_empty() && w.did("checkout").is_empty() && w.did("state").is_empty());
    w.calls.clear();
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, Vec::<String>::new());
}

#[test]
fn a_suite_with_only_page_tests_red_names_them_as_page_tests() {
    let mut w = made();
    w.runs = VecDeque::from([done(100, PAGE_FAILS), done(100, PAGE_FAILS)]);
    assert!(matches!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Red { .. }
    ));
    let page =
        "ticket-workflow::testsuite::chrome::ui_kit::the_ui_kit_renders_clean_in_every_theme";
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly".to_string(),
            format!("state pages main abc1234 {page}")
        ]
    );
}

#[test]
fn the_release_suite_writes_its_run_for_the_card() {
    let mut w = made();
    w.runs = VecDeque::from([done(100, FAILS), done(100, FAILS)]);
    let ended = TestsJob::release_suite(&mut w, SHA);
    assert!(matches!(
        ended,
        Suite::Red {
            found: Found::RerunRed,
            ..
        }
    ));
    assert_eq!(
        w.said[0],
        "tests main abc1234: the full suite, for the release"
    );
    assert_eq!(w.said.last().unwrap(), "tests main abc1234: failed");
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state failed main abc1234"
        ]
    );

    let mut w = made();
    assert_eq!(TestsJob::release_suite(&mut w, SHA), Suite::Green);
    assert_eq!(
        w.said[0],
        "tests main abc1234: the full suite, for the release"
    );
    assert_eq!(w.said.last().unwrap(), "tests main abc1234: passed");
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state passed main abc1234"
        ]
    );
}

#[test]
fn a_run_the_mac_slept_through_or_yielded_does_not_count() {
    let mut w = made();
    w.runs = VecDeque::from([done(100, FAILS)]);
    w.sleeps = VecDeque::from([10.0, 100.0]);
    assert!(matches!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Stopped(_)
    ));
    assert_eq!(
        &w.said[w.said.len() - 2..],
        [
            "  suite abc1234: the Mac slept during the run: it does not count, run again",
            "tests main abc1234: the Mac slept",
        ]
    );
    assert_eq!(
        (w.did("add").len(), w.calls.last().unwrap().as_str()),
        (0, "state idle")
    );

    let mut w = made();
    w.runs = VecDeque::from([Ran::Yielded(vec![wait()])]);
    assert_eq!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Yielded("PRJ-1 waits for the Mac".to_string())
    );
    assert_eq!(
        w.said.last().unwrap(),
        "tests main abc1234: yielded: PRJ-1 waits for the Mac"
    );
    assert_eq!(w.calls.last().unwrap(), "state idle");

    let mut w = made();
    w.runs = VecDeque::from([done(100, FAILS), done(100, FAILS)]);
    w.sleeps = VecDeque::from([0.0, 0.0, 61.0]);
    assert!(matches!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Stopped(_)
    ));
    assert_eq!(
        &w.said[w.said.len() - 2..],
        [
            "  suite abc1234: the Mac slept during the rerun: it does not count, run again",
            "tests main abc1234: the Mac slept",
        ]
    );
}

#[test]
fn no_checkout_says_so_and_stops_the_release_suite() {
    let mut w = made();
    w.checkouts = VecDeque::from(["fatal: bad object".to_string()]);
    assert_eq!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Stopped("no checkout: fatal: bad object".to_string())
    );
    assert_eq!(
        w.said,
        ["tests main abc1234: no checkout: fatal: bad object"]
    );
    assert_eq!(
        (w.did("run").len(), w.calls.last().unwrap().as_str()),
        (0, "state idle")
    );

    let locked = "fatal: Unable to create '/w/test/.git/index.lock': File exists.";
    let mut w = made();
    w.checkouts = VecDeque::from([locked.to_string()]);
    w.lock = Some(Lock {
        minutes: 12,
        held: false,
    });
    assert_eq!(TestsJob::release_suite(&mut w, SHA), Suite::Green);
    assert_eq!(w.said[0], "tests main abc1234: removed an index.lock of 12 min in ../pr-watch-work/test that no git held");
    assert_eq!((w.did("unlock").len(), w.did("checkout").len()), (1, 2));
    for lock in [
        Lock {
            minutes: 12,
            held: true,
        },
        Lock {
            minutes: 9,
            held: false,
        },
    ] {
        let mut w = made();
        w.checkouts = VecDeque::from([locked.to_string()]);
        w.lock = Some(lock);
        assert!(matches!(
            TestsJob::release_suite(&mut w, SHA),
            Suite::Stopped(_)
        ));
        assert_eq!(w.did("unlock").len(), 0);
    }
}

#[test]
fn stop_pause_and_a_waiting_ticket_start_no_look() {
    let mut w = made();
    w.stopped = true;
    assert!(matches!(w.look(), Look::Stopped));
    assert_eq!(
        (w.calls.clone(), w.said.clone()),
        (
            vec!["state off".to_string()],
            vec!["tests: stopped by you".to_string()]
        )
    );

    let mut w = made();
    w.paused = true;
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, Vec::<String>::new());

    let mut w = made();
    w.waits = vec![wait()];
    assert!(matches!(w.look(), Look::Hold));
    assert_eq!(w.calls, Vec::<String>::new());

    let mut w = made();
    w.tag = String::new();
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, Vec::<String>::new());

    let mut w = made();
    w.later = vec![wait()];
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!((w.did("sonar").len(), w.scanned.as_str()), (0, "v1.2.3"));
}

#[test]
fn a_rerun_that_passes_queues_flakes() {
    let mut w = made();
    w.runs = VecDeque::from([
        done(100, FAILS),
        done(0, "     Summary [ 1.0s] 1 test run: 1 passed"),
    ]);
    assert_eq!(TestsJob::release_suite(&mut w, SHA), Suite::Green);
    assert_eq!(
        w.did("flaky"),
        ["flaky 2026-10-07 14:41 abc1234 prw::testsuite::status::the_x"]
    );
    assert_eq!(w.did("add"), ["add flaky-the-x tests"]);
    assert!(
        w.said
            .contains(&"  rerun passed: flakes under load".to_string())
            && w.said.contains(&"tests main abc1234: passed".to_string())
    );
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state passed main abc1234"
        ]
    );

    let mut w = made();
    w.runs = VecDeque::from([done(
        101,
        "   Compiling prw\nerror[E0425]: cannot find value `x`\nwarning: later",
    )]);
    assert_eq!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Red {
            log: LOG.to_string(),
            failed: vec!["FAIL cargo: error[E0425]: cannot find value `x`".to_string()],
            found: Found::RerunRed,
        }
    );
    assert_eq!(
        w.said[1],
        "  suite abc1234: error[E0425]: cannot find value `x` (see /t/sessions/suite-abc1234.log)"
    );
    assert_eq!(w.did("run").len(), 1);
}

#[test]
fn a_look_at_a_failed_actions_run_queues_an_item_that_says_one_run() {
    let mut w = made();
    w.scanned = "v1.2.3".into();
    w.actions_run = Some(ActionsRun {
        id: "9003".into(),
        night: NIGHT,
        sha: SHA.into(),
        passed: false,
        incomplete: false,
        tests: Some(50),
        failed: vec!["FAIL prw::testsuite::status::the_x: left is not right".into()],
        systems: vec![],
        log: LOG.into(),
        systems_log: SYSTEMS_LOG.into(),
    });
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.did("add"), ["add bug-prw-testsuite-status-the-x tests"]);
    let texts = w.did("text ");
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains(ONE_RUN), "{}", texts[0]);
    assert!(!texts[0].contains(RERAN_RED), "{}", texts[0]);
}

#[test]
fn new_code_starts_the_job_again_between_two_looks() {
    let mut w = made();
    w.codes = VecDeque::from(["one".to_string(), "two".to_string()]);
    TestsJob::run(&mut w);
    assert_eq!(w.said.last().unwrap(), NEW_CODE);
    assert_eq!(w.calls.last().unwrap(), "again");
    assert_eq!((w.did("nap").len(), w.scanned.as_str()), (0, "v1.2.3"));

    let mut w = made();
    w.scanned = "v1.2.3".into();
    w.stop_at = 2;
    TestsJob::run(&mut w);
    assert_eq!(w.calls, ["nap 120", "nap 120", "state off"]);
    assert_eq!(w.said, ["tests: stopped by you"]);

    let mut w = made();
    w.waits = vec![wait()];
    w.stop_at = 1;
    TestsJob::run(&mut w);
    assert_eq!(w.calls, ["nap 10", "state off"]);
}

#[test]
fn walk_closes_an_open_run_on_disk_full_or_sleep() {
    use prw_dev::reader::jobs::{walk, Ran as WalkRan, Walked};

    let disk_full = vec![
        "2026-12-05 21:00 tests main abc1234: the full suite, for the release".to_string(),
        "2026-12-05 21:05 tests main abc1234: disk full, main disk 3 GB free".to_string(),
    ];
    let Walked {
        runs,
        job_lines: job,
    } = walk(&disk_full);
    assert_eq!(runs.len(), 1);
    assert!(!runs[0].is_open());
    assert_eq!(runs[0].state, WalkRan::Idle);
    assert!(job.contains(&1));

    let slept = vec![
        "2026-12-05 21:00 tests main abc1234: the full suite, for the release".to_string(),
        "2026-12-05 21:05   suite abc1234: the Mac slept during the run: it does not count, run again".to_string(),
        "2026-12-05 21:05 tests main abc1234: the Mac slept".to_string(),
    ];
    let Walked {
        runs,
        job_lines: job,
    } = walk(&slept);
    assert_eq!(runs.len(), 1);
    assert!(!runs[0].is_open());
    assert_eq!(runs[0].state, WalkRan::Idle);
    assert!(job.contains(&2));
}

#[test]
fn actions_suite_skips_local_cargo_and_reports_pass_or_fail() {
    let mut w = made();
    w.actions_suite_result = Some(ActionsSuite::Passed {
        tests: 420,
        log: LOG.into(),
    });
    assert_eq!(TestsJob::release_suite(&mut w, SHA), Suite::Green);
    assert_eq!(w.did("checkout"), Vec::<&str>::new());
    assert_eq!(w.did("run"), Vec::<&str>::new());
    let running_at = w
        .calls
        .iter()
        .position(|c| c == "state running main abc1234 nightly")
        .unwrap();
    let actions_at = w
        .calls
        .iter()
        .position(|c| c == &format!("actions_suite {SHA}"))
        .unwrap();
    assert!(running_at < actions_at);
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state passed main abc1234"
        ]
    );

    let mut w = made();
    w.actions_suite_result = Some(ActionsSuite::Failed {
        failed: vec!["FAIL prw::testsuite::status::the_x: boom".into()],
        log: LOG.into(),
    });
    assert_eq!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Red {
            log: LOG.into(),
            failed: vec!["FAIL prw::testsuite::status::the_x: boom".into()],
            found: Found::OneRun,
        }
    );
    assert_eq!(w.did("checkout"), Vec::<&str>::new());
    assert_eq!(w.did("run"), Vec::<&str>::new());
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state failed main abc1234"
        ]
    );

    let mut w = made();
    let page =
        "ticket-workflow::testsuite::chrome::ui_kit::the_ui_kit_renders_clean_in_every_theme";
    w.actions_suite_result = Some(ActionsSuite::Failed {
        failed: vec![format!("FAIL {page}: mismatch")],
        log: LOG.into(),
    });
    assert!(matches!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Red { .. }
    ));
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly".to_string(),
            format!("state pages main abc1234 {page}"),
        ]
    );
}

#[test]
fn look_queues_bugs_from_new_actions_run_once() {
    let mut w = made();
    w.scanned = "v1.2.3".into();
    w.actions_run = Some(ActionsRun {
        id: "9001".into(),
        night: NIGHT,
        sha: SHA.into(),
        passed: false,
        incomplete: false,
        tests: Some(50),
        failed: vec!["FAIL prw::testsuite::status::the_x: left is not right".into()],
        systems: vec![],
        log: LOG.into(),
        systems_log: SYSTEMS_LOG.into(),
    });
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.seen_actions, "9001");
    assert_eq!(w.did("add"), ["add bug-prw-testsuite-status-the-x tests"]);
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state failed main abc1234",
            "state failed main abc1234 prw::testsuite::status::the_x",
            "state queued main abc1234 prw::testsuite::status::the_x",
        ]
    );
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.did("add").len(), 1);

    let mut w = made();
    w.scanned = "v1.2.3".into();
    w.actions_run = Some(ActionsRun {
        id: "9002".into(),
        night: NIGHT,
        sha: SHA.into(),
        passed: true,
        incomplete: false,
        tests: Some(90),
        failed: vec![],
        systems: vec![],
        log: LOG.into(),
        systems_log: SYSTEMS_LOG.into(),
    });
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.seen_actions, "9002");
    assert_eq!(w.did("add"), Vec::<&str>::new());
    assert!(w
        .said
        .iter()
        .any(|l| l.contains("macOS passed on GitHub Actions (Ran 90 tests)")));
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state passed main abc1234"
        ]
    );

    let prev = json!({
        "state": "failed",
        "tag": "main 0000000",
        "since": "2026-10-01T01:00:00",
        "failed": ["old::test"],
        "queued": ["old::test"],
        "pages": true,
    });
    let started = JobFile::next(
        &prev,
        Step::Running,
        "main abc1234",
        "nightly",
        &at(7, 14, 41),
    );
    let passed = JobFile::next(&started, Step::Passed, "main abc1234", "", &at(7, 14, 41));
    assert_eq!(passed["failed"], json!([]));
    assert_eq!(passed["queued"], json!([]));
    assert_eq!(passed["pages"], json!(null));
    assert_eq!(passed["minutes"], json!(0));
}

#[test]
fn a_finished_run_waits_while_a_lane_suite_runs_and_is_read_at_a_later_look() {
    let mut w = made();
    w.scanned = "v1.2.3".into();
    w.actions_run = Some(ActionsRun {
        id: "9001".into(),
        night: NIGHT,
        sha: SHA.into(),
        passed: false,
        incomplete: false,
        tests: Some(50),
        failed: vec!["FAIL prw::testsuite::status::the_x: left is not right".into()],
        systems: vec![],
        log: LOG.into(),
        systems_log: SYSTEMS_LOG.into(),
    });
    w.suite_runs = true;
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.did("state"), Vec::<&str>::new());
    assert_eq!(w.did("add"), Vec::<&str>::new());
    assert_eq!(w.seen_actions, "");
    assert_eq!(w.said, Vec::<String>::new());

    w.suite_runs = false;
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.seen_actions, "9001");
    assert_eq!(w.did("add"), ["add bug-prw-testsuite-status-the-x tests"]);
    assert_eq!(
        w.did("state"),
        [
            "state running main abc1234 nightly",
            "state failed main abc1234",
            "state failed main abc1234 prw::testsuite::status::the_x",
            "state queued main abc1234 prw::testsuite::status::the_x",
        ]
    );
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.did("add").len(), 1);
    assert_eq!(w.did("state").len(), 4);
}

#[test]
fn parse_jobs_extracts_nextest_and_build_errors() {
    let pass_jobs = vec![
        ActionsJob {
            name: "macos".into(),
            conclusion: "success".into(),
            steps: vec![],
            log: "2026-12-13T03:00:01.1234567Z      Summary [ 1.0s] 120 tests run: 120 passed\n"
                .into(),
        },
        ActionsJob {
            name: "linux".into(),
            conclusion: "success".into(),
            steps: vec![],
            log: "2026-12-13T03:00:05.1234567Z      Summary [ 1.2s] 120 tests run: 120 passed\n"
                .into(),
        },
    ];
    let ok = ActionsResult::parse_jobs(&pass_jobs);
    assert!(ok.passed);
    assert_eq!(ok.tests, 240);
    assert_eq!(ok.failed, Vec::<String>::new());

    let fail_nextest = vec![ActionsJob {
        name: "windows".into(),
        conclusion: "failure".into(),
        steps: vec![ActionsStep {
            name: "Test".into(),
            conclusion: "failure".into(),
        }],
        log: "2026-12-13T03:01:00.0000000Z         FAIL [ 0.5s] ( 1/5) prw::testsuite status::the_x\n\
              2026-12-13T03:01:00.0000000Z thread 'status::the_x' panicked at src/a.rs:1:1:\n\
              2026-12-13T03:01:00.0000000Z assertion failed\n"
            .into(),
    }];
    let red_test = ActionsResult::parse_jobs(&fail_nextest);
    assert!(!red_test.passed);
    assert_eq!(
        red_test.failed,
        ["FAIL prw::testsuite::status::the_x: assertion failed"]
    );

    let fail_build = vec![ActionsJob {
        name: "linux".into(),
        conclusion: "failure".into(),
        steps: vec![ActionsStep {
            name: "Clippy".into(),
            conclusion: "failure".into(),
        }],
        log: "2026-12-13T03:02:00.0000000Z    Compiling prw\n\
              2026-12-13T03:02:01.0000000Z error[E0425]: cannot find value `x`\n\
              2026-12-13T03:02:01.0000000Z   --> crates/core/src/a.rs:10:5\n"
            .into(),
    }];
    let red_build = ActionsResult::parse_jobs(&fail_build);
    assert!(!red_build.passed);
    assert_eq!(
        red_build.failed,
        ["FAIL cargo: linux: Clippy: cannot find value `x`, crates/core/src/a.rs:10"]
    );

    let cancelled = vec![
        ActionsJob {
            name: "macos".into(),
            conclusion: "success".into(),
            steps: vec![],
            log: "2026-12-13T03:00:01Z      Summary [ 1.0s] 99 tests run: 99 passed\n".into(),
        },
        ActionsJob {
            name: "windows".into(),
            conclusion: "cancelled".into(),
            steps: vec![],
            log: String::new(),
        },
    ];
    let with_cancel = ActionsResult::parse_jobs(&cancelled);
    assert!(!with_cancel.passed);
    assert_eq!(with_cancel.failed, Vec::<String>::new());
    assert_eq!(with_cancel.incomplete, ["windows"]);

    let release_jobs = vec![
        half("macos-1", "success", 150),
        half("macos-2", "success", 100),
        ActionsJob {
            name: "windows".into(),
            conclusion: "failure".into(),
            steps: vec![ActionsStep {
                name: "Test".into(),
                conclusion: "failure".into(),
            }],
            log: "2026-12-13T03:00:02Z error[E0433]: failed to resolve\n".into(),
        },
    ];
    let release = ActionsResult::parse_release_jobs(&release_jobs);
    assert!(release.passed);
    assert_eq!(release.tests, 250);
    assert_eq!(release.failed, Vec::<String>::new());
}

fn half(name: &str, conclusion: &str, tests: u64) -> ActionsJob {
    let red = conclusion == "failure";
    ActionsJob {
        name: name.into(),
        conclusion: conclusion.into(),
        steps: if red {
            vec![ActionsStep {
                name: "Test".into(),
                conclusion: "failure".into(),
            }]
        } else {
            vec![]
        },
        log: if red {
            format!(
                "2026-12-13T03:01:00Z         FAIL [ 0.5s] ( 1/5) prw::testsuite status::in_{}\n2026-12-13T03:01:00Z thread 'status::in_{}' panicked at src/a.rs:1:1:\n2026-12-13T03:01:00Z boom\n",
                name.replace('-', "_"),
                name.replace('-', "_")
            )
        } else {
            format!("2026-12-13T03:00:01Z      Summary [ 1.0s] {tests} tests run: {tests} passed\n")
        },
    }
}

#[test]
fn a_release_passes_when_both_mac_halves_pass_and_its_tests_are_their_sum() {
    let jobs = vec![
        half("macos-1", "success", 120),
        half("macos-2", "success", 80),
    ];
    let release = ActionsResult::parse_release_jobs(&jobs);
    assert!(release.passed);
    assert_eq!(release.tests, 200);
    assert_eq!(release.incomplete, Vec::<String>::new());
}

#[test]
fn a_release_fails_with_the_tests_of_the_one_mac_half_that_is_red() {
    let jobs = vec![
        half("macos-1", "success", 120),
        half("macos-2", "failure", 0),
    ];
    let release = ActionsResult::parse_release_jobs(&jobs);
    assert!(!release.passed);
    assert_eq!(release.failed.len(), 1, "{:?}", release.failed);
    assert!(
        release.failed[0].contains("in_macos_2"),
        "{:?}",
        release.failed
    );
    assert_eq!(release.incomplete, Vec::<String>::new());
}

#[test]
fn a_release_names_both_lists_when_both_mac_halves_are_red() {
    let jobs = vec![half("macos-1", "failure", 0), half("macos-2", "failure", 0)];
    let release = ActionsResult::parse_release_jobs(&jobs);
    assert!(!release.passed);
    assert_eq!(release.failed.len(), 2, "{:?}", release.failed);
    assert!(release.failed[0].contains("in_macos_1") && release.failed[1].contains("in_macos_2"));
}

#[test]
fn a_release_has_no_answer_while_one_mac_half_is_cancelled() {
    let jobs = vec![
        half("macos-1", "success", 120),
        half("macos-2", "cancelled", 0),
    ];
    let release = ActionsResult::parse_release_jobs(&jobs);
    assert!(!release.passed);
    assert_eq!(release.failed, Vec::<String>::new());
    assert_eq!(release.incomplete, ["macos-2"]);
}

#[test]
fn a_release_has_no_answer_when_one_mac_half_is_absent() {
    for (present, absent) in [("macos-1", "macos-2"), ("macos-2", "macos-1")] {
        let jobs = vec![half(present, "success", 120)];
        let release = ActionsResult::parse_release_jobs(&jobs);
        assert!(!release.passed, "{present} alone passed a release");
        assert_eq!(release.incomplete, [absent]);
    }
}

#[test]
fn a_release_with_no_mac_half_names_both() {
    let release = ActionsResult::parse_release_jobs(&[half("windows", "success", 5)]);
    assert!(!release.passed);
    assert_eq!(release.incomplete, ["macos-1", "macos-2"]);
}

#[test]
fn actions_suite_stopped_returns_stopped_without_local_fallback() {
    let mut w = made();
    w.actions_suite_result = Some(ActionsSuite::Stopped);
    assert_eq!(
        TestsJob::release_suite(&mut w, SHA),
        Suite::Stopped("stopped by you".into())
    );
    assert_eq!(w.did("checkout"), Vec::<&str>::new());
    assert_eq!(w.did("run"), Vec::<&str>::new());
    assert_eq!(
        w.did("state"),
        ["state running main abc1234 nightly", "state idle"]
    );
}

fn commit_file(dir: &Path, name: &str) -> String {
    fs::write(dir.join(name), name).unwrap();
    queueworld::git(dir, &["add", "-A"]);
    queueworld::git(dir, &["commit", "-q", "-m", name]);
    queueworld::git(dir, &["rev-parse", "HEAD"])
}

fn origin_has_ref(origin: &Path, full_ref: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(origin)
        .args(["show-ref", "--verify", "--quiet", full_ref])
        .status()
        .is_ok_and(|s| s.success())
}

fn ship_for(w: &queueworld::World) -> Ship {
    let mut ship = Ship::on(queueworld::queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.loud = false;
    ship
}

#[test]
fn actions_client_pushes_polls_gates_on_macos_and_deletes_release_branch() {
    let w = queueworld::ready("actions-pass");
    let sha = commit_file(&w.clone, "a.txt");
    let runs_calls = Arc::new(AtomicUsize::new(0));
    let jobs_calls = Arc::new(AtomicUsize::new(0));
    let runs_c = Arc::clone(&runs_calls);
    let jobs_c = Arc::clone(&jobs_calls);
    let sha_expect = sha.clone();
    let (base, done, server) = serve_http(move |first| {
        let runs_prefix =
            format!("GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?head_sha={sha_expect}");
        if first.starts_with(&runs_prefix) {
            let n = runs_c.fetch_add(1, Ordering::Relaxed);
            if n == 0 {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[]}"#.into(),
                )
            } else {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[{"id":1101,"status":"in_progress","conclusion":null}]}"#
                        .into(),
                )
            }
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1101/jobs")) {
            let n = jobs_c.fetch_add(1, Ordering::Relaxed);
            if n == 0 {
                (
                    "200 OK",
                    "application/json",
                    r#"{"jobs":[{"id":601,"name":"macos-1","status":"in_progress","conclusion":null},{"id":701,"name":"macos-2","status":"in_progress","conclusion":null},{"id":602,"name":"windows","status":"in_progress","conclusion":null}]}"#.into(),
                )
            } else {
                (
                    "200 OK",
                    "application/json",
                    r#"{"jobs":[{"id":601,"name":"macos-1","status":"completed","conclusion":"success","steps":[]},{"id":701,"name":"macos-2","status":"completed","conclusion":"success","steps":[]},{"id":602,"name":"windows","status":"completed","conclusion":"failure","steps":[]}]}"#.into(),
                )
            }
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/601/logs"))
            || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/701/logs"))
        {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:00:01Z      Summary [ 1.0s] 150 tests run: 150 passed\n".into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/602/logs")) {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:00:02Z error[E0433]: unix only\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("suite.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(2),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || false);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert_eq!(
        suite,
        ActionsSuite::Passed {
            tests: 300,
            log: log_path.display().to_string(),
        }
    );
    let logged = fs::read_to_string(&log_path).unwrap();
    assert!(
        logged.contains("== macos-1 ==")
            && logged.contains("== macos-2 ==")
            && logged.contains("== windows ==")
    );
    assert!(!origin_has_ref(
        &w.origin,
        &format!("refs/heads/{RELEASE_BRANCH}")
    ));
}

#[test]
fn actions_client_waits_for_the_second_mac_half_after_the_first_is_done() {
    let w = queueworld::ready("actions-halves");
    let sha = commit_file(&w.clone, "a.txt");
    let runs_calls = Arc::new(AtomicUsize::new(0));
    let jobs_calls = Arc::new(AtomicUsize::new(0));
    let runs_c = Arc::clone(&runs_calls);
    let jobs_c = Arc::clone(&jobs_calls);
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs"
        )) {
            let body = if runs_c.fetch_add(1, Ordering::Relaxed) == 0 {
                r#"{"workflow_runs":[]}"#
            } else {
                r#"{"workflow_runs":[{"id":1109,"status":"in_progress","conclusion":null}]}"#
            };
            ("200 OK", "application/json", body.into())
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1109/jobs")) {
            let second = if jobs_c.fetch_add(1, Ordering::Relaxed) == 0 {
                r#"{"id":902,"name":"macos-2","status":"in_progress","conclusion":null}"#
            } else {
                r#"{"id":902,"name":"macos-2","status":"completed","conclusion":"success","steps":[]}"#
            };
            (
                "200 OK",
                "application/json",
                format!(
                    r#"{{"jobs":[{{"id":901,"name":"macos-1","status":"completed","conclusion":"success","steps":[]}},{second}]}}"#
                ),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/901/logs")) {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:00:01Z      Summary [ 1.0s] 70 tests run: 70 passed\n".into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/902/logs")) {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:00:01Z      Summary [ 1.0s] 30 tests run: 30 passed\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("halves.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(2),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || false);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert_eq!(
        suite,
        ActionsSuite::Passed {
            tests: 100,
            log: log_path.display().to_string(),
        }
    );
    assert!(jobs_calls.load(Ordering::Relaxed) >= 2);
}

#[test]
fn actions_client_stopped_cancels_run_deletes_branch_and_returns_stopped() {
    let w = queueworld::ready("actions-stop");
    let sha = commit_file(&w.clone, "a.txt");
    let runs_calls = Arc::new(AtomicUsize::new(0));
    let cancel_called = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::new(AtomicBool::new(false));
    let runs_c = Arc::clone(&runs_calls);
    let cancel_c = Arc::clone(&cancel_called);
    let stop_c = Arc::clone(&stop_flag);
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs"
        )) {
            if runs_c.fetch_add(1, Ordering::Relaxed) == 0 {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[]}"#.into(),
                )
            } else {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[{"id":1102,"status":"in_progress","conclusion":null}]}"#
                        .into(),
                )
            }
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1102/jobs")) {
            stop_c.store(true, Ordering::Relaxed);
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":611,"name":"macos-1","status":"in_progress","conclusion":null},{"id":711,"name":"macos-2","status":"in_progress","conclusion":null}]}"#
                    .into(),
            )
        } else if first.starts_with(&format!("POST /repos/{COPY}/actions/runs/1102/cancel")) {
            cancel_c.store(true, Ordering::Relaxed);
            ("202 Accepted", "application/json", "{}".into())
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("suite.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(2),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || {
            stop_flag.load(Ordering::Relaxed)
        });
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert_eq!(suite, ActionsSuite::Stopped);
    assert!(cancel_called.load(Ordering::Relaxed));
    assert!(!origin_has_ref(
        &w.origin,
        &format!("refs/heads/{RELEASE_BRANCH}")
    ));
}

#[test]
fn actions_client_cancelled_gating_job_is_unavailable_and_deletes_branch() {
    let w = queueworld::ready("actions-cancel");
    let sha = commit_file(&w.clone, "a.txt");
    let runs_calls = Arc::new(AtomicUsize::new(0));
    let runs_c = Arc::clone(&runs_calls);
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs"
        )) {
            if runs_c.fetch_add(1, Ordering::Relaxed) == 0 {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[]}"#.into(),
                )
            } else {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[{"id":1103,"status":"in_progress","conclusion":null}]}"#
                        .into(),
                )
            }
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1103/jobs")) {
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":621,"name":"macos-1","status":"completed","conclusion":"cancelled","steps":[]},{"id":721,"name":"macos-2","status":"completed","conclusion":"cancelled","steps":[]},{"id":622,"name":"windows","status":"completed","conclusion":"failure","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/")) {
            ("200 OK", "text/plain", String::new())
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("suite.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(2),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || false);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert!(matches!(suite, ActionsSuite::Unavailable(_)));
    assert!(!origin_has_ref(
        &w.origin,
        &format!("refs/heads/{RELEASE_BRANCH}")
    ));
}

#[test]
fn actions_client_reuses_completed_run_and_latest_run_reads_main() {
    let w = queueworld::ready("actions-reuse");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?head_sha={sha_json}"
        )) {
            (
                "200 OK",
                "application/json",
                r#"{"workflow_runs":[{"id":1104,"status":"completed","conclusion":"success"}]}"#
                    .into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1104/jobs")) {
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":631,"name":"macos-1","status":"completed","conclusion":"success","steps":[]},{"id":731,"name":"macos-2","status":"completed","conclusion":"success","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/631/logs"))
            || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/731/logs"))
        {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:00:01Z      Summary [ 1.0s] 88 tests run: 88 passed\n".into(),
            )
        } else if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?branch=main"
        )) {
            (
                "200 OK",
                "application/json",
                format!(
                    r#"{{"workflow_runs":[{{"id":1105,"head_sha":"{sha_json}","status":"completed","conclusion":"failure","event":"schedule","created_at":"2026-10-07T03:12:00Z","head_repository":{{"full_name":"{COPY}"}}}}]}}"#
                ),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1105/jobs")) {
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":632,"name":"macos-1","status":"completed","conclusion":"failure","steps":[]},{"id":732,"name":"macos-2","status":"completed","conclusion":"failure","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/632/logs"))
            || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/732/logs"))
        {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:01:00Z         FAIL [ 0.5s] ( 1/5) prw::testsuite status::the_x\n2026-12-13T03:01:00Z thread 'status::the_x' panicked at src/a.rs:1:1:\n2026-12-13T03:01:00Z boom\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let client = ActionsClient::new(&ship).with_test_options(
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_millis(10),
    );
    let log_path = w.tmp.join("reuse.log");
    let reused = client.run_suite(&sha, &log_path.display().to_string(), &mut || false);
    assert_eq!(
        reused,
        ActionsSuite::Passed {
            tests: 176,
            log: log_path.display().to_string(),
        }
    );
    assert!(!origin_has_ref(
        &w.origin,
        &format!("refs/heads/{RELEASE_BRANCH}")
    ));

    let seen = client
        .latest_run("1105", &mut |_| panic!("seen run should not write log"))
        .unwrap();
    assert_eq!(
        seen,
        Some(ActionsRun {
            id: "1105".into(),
            night: NIGHT,
            sha: sha.clone(),
            passed: false,
            incomplete: false,
            tests: None,
            failed: vec![],
            systems: vec![],
            log: String::new(),
            systems_log: String::new(),
        })
    );

    let main_log = w.tmp.join("main.log");
    let the_x = Broken {
        fails: vec![Bad {
            name: "prw::testsuite::status::the_x".into(),
            error: "boom".into(),
        }],
        ..Broken::default()
    };
    let the_x_once = Answer::Broken(the_x);
    let fresh = client
        .latest_run("", &mut |_| main_log.display().to_string())
        .unwrap();
    assert_eq!(
        fresh,
        Some(ActionsRun {
            id: "1105".into(),
            night: NIGHT,
            sha: sha.clone(),
            passed: false,
            incomplete: false,
            tests: None,
            failed: vec!["FAIL prw::testsuite::status::the_x: boom".into()],
            systems: night(Answer::Silent, Answer::Silent, the_x_once),
            log: main_log.display().to_string(),
            systems_log: systems_log(&w, &sha),
        })
    );
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();
}

#[test]
fn actions_client_retries_fresh_run_after_stale_failed_run() {
    let w = queueworld::ready("actions-retry");
    let sha = commit_file(&w.clone, "a.txt");
    let runs_calls = Arc::new(AtomicUsize::new(0));
    let runs_c = Arc::clone(&runs_calls);
    let sha_json = sha.clone();
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?head_sha={sha_json}"
        )) {
            if runs_c.fetch_add(1, Ordering::Relaxed) == 0 {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[{"id":1106,"status":"completed","conclusion":"failure"}]}"#
                        .into(),
                )
            } else {
                (
                    "200 OK",
                    "application/json",
                    r#"{"workflow_runs":[{"id":1107,"status":"in_progress","conclusion":null},{"id":1106,"status":"completed","conclusion":"failure"}]}"#
                        .into(),
                )
            }
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1106/jobs")) {
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":641,"name":"macos-1","status":"completed","conclusion":"failure","steps":[]},{"id":741,"name":"macos-2","status":"completed","conclusion":"failure","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/641/logs"))
            || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/741/logs"))
        {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:01:00Z         FAIL [ 0.5s] ( 1/5) prw::testsuite status::the_x\n2026-12-13T03:01:00Z thread 'status::the_x' panicked at src/a.rs:1:1:\n2026-12-13T03:01:00Z stale flake\n".into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1107/jobs")) {
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":642,"name":"macos-1","status":"completed","conclusion":"success","steps":[]},{"id":742,"name":"macos-2","status":"completed","conclusion":"success","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/642/logs"))
            || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/742/logs"))
        {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:02:00Z      Summary [ 1.0s] 120 tests run: 120 passed\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("retry.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(2),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || false);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert_eq!(
        suite,
        ActionsSuite::Passed {
            tests: 240,
            log: log_path.display().to_string(),
        }
    );
    assert!(!origin_has_ref(
        &w.origin,
        &format!("refs/heads/{RELEASE_BRANCH}")
    ));
}

#[test]
fn latest_run_marks_incomplete_run_seen_without_queuing_or_refetching() {
    let w = queueworld::ready("actions-incomplete");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let jobs_calls = Arc::new(AtomicUsize::new(0));
    let jobs_c = Arc::clone(&jobs_calls);
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?branch=main"
        )) {
            (
                "200 OK",
                "application/json",
                format!(
                    r#"{{"workflow_runs":[{{"id":1108,"head_sha":"{sha_json}","status":"completed","conclusion":"failure","event":"schedule","created_at":"2026-10-07T03:12:00Z","head_repository":{{"full_name":"{COPY}"}}}}]}}"#
                ),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1108/jobs")) {
            jobs_c.fetch_add(1, Ordering::Relaxed);
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":651,"name":"macos-1","status":"completed","conclusion":"cancelled","steps":[]},{"id":751,"name":"macos-2","status":"completed","conclusion":"cancelled","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/651/logs"))
            || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/751/logs"))
        {
            ("200 OK", "text/plain", String::new())
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let client = ActionsClient::new(&ship).with_test_options(
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_millis(10),
    );
    let main_log = w.tmp.join("incomplete.log");
    let fresh = client
        .latest_run("", &mut |_| main_log.display().to_string())
        .unwrap();
    assert_eq!(
        fresh,
        Some(ActionsRun {
            id: "1108".into(),
            night: NIGHT,
            sha: sha.clone(),
            passed: false,
            incomplete: true,
            tests: None,
            failed: vec![],
            systems: night(Answer::Silent, Answer::Silent, Answer::Silent),
            log: main_log.display().to_string(),
            systems_log: systems_log(&w, &sha),
        })
    );
    assert_eq!(jobs_calls.load(Ordering::Relaxed), 1);

    let second = client
        .latest_run("1108", &mut |_| panic!("seen run should not write log"))
        .unwrap();
    assert_eq!(
        second,
        Some(ActionsRun {
            id: "1108".into(),
            night: NIGHT,
            sha,
            passed: false,
            incomplete: false,
            tests: None,
            failed: vec![],
            systems: vec![],
            log: String::new(),
            systems_log: String::new(),
        })
    );
    assert_eq!(jobs_calls.load(Ordering::Relaxed), 1);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    let mut look = made();
    look.scanned = "v1.2.3".into();
    look.actions_run = fresh;
    assert!(matches!(look.look(), Look::Nap));
    assert_eq!(look.seen_actions, "1108");
    assert_eq!(look.did("add"), Vec::<&str>::new());
    assert_eq!(look.did("state"), Vec::<&str>::new());
    assert!(look.said.iter().any(|l| l.contains("did not complete")));

    look.calls.clear();
    look.said.clear();
    look.actions_run = second;
    assert!(matches!(look.look(), Look::Nap));
    assert_eq!(look.calls, Vec::<String>::new());
    assert_eq!(look.said, Vec::<String>::new());
}

#[test]
fn a_night_that_cut_only_windows_is_read_and_its_windows_tests_are_queued_once() {
    let w = queueworld::ready("actions-windows-cut");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let asked = AtomicUsize::new(0);
    let (base, done, server) = serve_http(move |first| {
        let runs = format!("GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?branch=main");
        let log = |id: u32| format!("GET /repos/{COPY}/actions/jobs/{id}/logs");
        if first.starts_with(&runs) {
            let run = json!({
                "id": 1109,
                "head_sha": sha_json,
                "status": "completed",
                "conclusion": "cancelled",
                "event": "schedule",
                "created_at": "2026-10-07T03:12:00Z",
                "head_repository": { "full_name": COPY }
            });
            (
                "200 OK",
                "application/json",
                json!({ "workflow_runs": [run] }).to_string(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/1109/jobs")) {
            let job = |id: u32, name: &str, conclusion: &str| json!({ "id": id, "name": name, "status": "completed", "conclusion": conclusion, "steps": [] });
            let jobs = [
                job(1, "linux", "success"),
                job(2, "macos-1", "success"),
                job(3, "windows", "cancelled"),
                job(4, "macos-2", "success"),
            ];
            (
                "200 OK",
                "application/json",
                json!({ "jobs": jobs }).to_string(),
            )
        } else if first.starts_with(&log(3)) && asked.fetch_add(1, Ordering::Relaxed) == 0 {
            ("502 Bad Gateway", "text/plain", String::new())
        } else if first.starts_with(&log(1)) {
            ("404 Not Found", "text/plain", String::new())
        } else if first.starts_with(&log(3)) {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:01:00Z     Starting 9 tests across 1 binary\n2026-12-13T03:01:00Z         FAIL [ 0.5s] ( 1/9) prw::testsuite status::the_x\n2026-12-13T03:01:00Z      TIMEOUT [ 60.0s] ( 2/9) prw::testsuite status::the_y\n".into(),
            )
        } else if [2, 4].iter().any(|id| first.starts_with(&log(*id))) {
            (
                "200 OK",
                "text/plain",
                "2026-12-13T03:00:01Z      Summary [ 1.0s] 9 tests run: 9 passed\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("cut.log");
    let client = ActionsClient::new(&ship).with_test_options(
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_millis(10),
    );
    let unread = client.latest_run("", &mut |_| panic!("an unread night writes no log"));
    let run = client
        .latest_run("", &mut |_| log_path.display().to_string())
        .unwrap();
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    let mut look = made();
    look.scanned = "v1.2.3".into();
    let why = unread.unwrap_err().to_string();
    assert!(
        why.starts_with("the nightly run of 2026-10-07 is not read yet: ")
            && why.ends_with("actions/jobs/3/logs: HTTP 502"),
        "{why}"
    );
    look.unread_run = Some(why.clone());
    for _ in 0..2 {
        assert!(matches!(look.look(), Look::Nap));
    }
    assert_eq!(look.calls, Vec::<String>::new(), "not seen, nothing queued");
    assert_eq!(look.said, [format!("tests 2026-10-07: {why}")], "said once");

    fs::write(&log_path, "the release suite writes over the suite log").unwrap();
    let own_log = systems_log(&w, &sha);
    assert_eq!(run.as_ref().map(|r| &r.systems_log), Some(&own_log));
    assert!(fs::read_to_string(&own_log).unwrap().contains("the_x"));
    look.unread_run = None;
    look.actions_run = run;
    assert!(matches!(look.look(), Look::Nap));
    assert_eq!(look.seen_actions, "1109");
    let adds = look.did("add");
    assert_eq!(adds.len(), 1, "{:?}", look.said);
    assert!(
        adds[0].starts_with("add systems-windows-") && adds[0].ends_with(" bugs"),
        "{adds:?}"
    );
    assert_eq!(
        look.did("list windows"),
        ["list windows prw::testsuite::status::the_x,prw::testsuite::status::the_y"]
    );
    let last = look.calls.last().map(String::as_str);
    assert_eq!(last, Some("mark_actions 1109"), "seen only when told");
    let state = look.did("state");
    assert!(
        state
            .last()
            .is_some_and(|s| s.starts_with("state passed main ")),
        "macOS passed: {state:?}"
    );

    let said = format!(
        "tests main {}: macOS passed on GitHub Actions (Ran 18 tests)",
        &sha[..7]
    );
    assert_eq!(look.said.last(), Some(&said));

    look.calls.clear();
    look.said.clear();
    assert!(matches!(look.look(), Look::Nap));
    assert_eq!(look.calls, Vec::<String>::new(), "the run is seen");
    assert_eq!(look.said, Vec::<String>::new());
}

#[test]
fn a_list_of_runs_github_does_not_give_is_said_and_the_night_is_read_at_the_next_look() {
    let w = queueworld::ready("actions-list-unread");
    let asked = AtomicUsize::new(0);
    let (base, done, server) = serve_http(move |first| {
        if first.contains("/runs?branch=main") && asked.fetch_add(1, Ordering::Relaxed) == 0 {
            ("502 Bad Gateway", "text/plain", String::new())
        } else if first.contains("/runs?branch=main") {
            let run = json!({
                "id": 1110,
                "head_sha": SHA,
                "conclusion": "success",
                "event": "schedule",
                "created_at": "2026-10-07T03:12:00Z",
                "head_repository": { "full_name": COPY }
            });
            (
                "200 OK",
                "application/json",
                json!({ "workflow_runs": [run] }).to_string(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let client = ActionsClient::new(&ship).with_test_options(
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_millis(10),
    );
    let read = || client.latest_run("1110", &mut |_| panic!("a seen run writes no log"));
    let (unread, night) = (read(), read());
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    let why = unread.unwrap_err().to_string();
    assert!(
        why.starts_with("the list of nightly runs is not read: ") && why.ends_with("HTTP 502"),
        "{why}"
    );
    assert_eq!(night.unwrap().map(|run| run.id), Some("1110".to_string()));

    let mut look = made();
    look.scanned = "v1.2.3".into();
    look.unread_run = Some(why.clone());
    for day in [7, 7, 8] {
        look.now = at(day, 14, 41);
        assert!(matches!(look.look(), Look::Nap));
    }
    assert_eq!(look.calls, Vec::<String>::new(), "nothing is marked");
    let said = |day: i8| format!("tests 2026-10-{day:02}: {why}");
    assert_eq!(look.said, [said(7), said(8)], "once a day");
}

#[test]
fn a_night_with_no_run_is_said_once_and_only_after_nine_utc() {
    let mut w = made();
    w.scanned = "v1.2.3".into();
    w.seen_actions = "9001".into();
    w.actions_run = Some(ActionsRun {
        id: "9001".into(),
        night: NIGHT,
        sha: SHA.into(),
        passed: true,
        incomplete: false,
        tests: None,
        failed: vec![],
        systems: vec![],
        log: String::new(),
        systems_log: String::new(),
    });
    let utc = |day: i8, hour: i8, minute: i8| {
        date(2026, 10, day)
            .at(hour, minute, 0, 0)
            .to_zoned(TimeZone::UTC)
            .unwrap()
    };
    let missing = |day: i8| {
        format!("tests: no nightly run of 2026-10-{day:02} has ended at GitHub by 09:00 UTC, the last is of 2026-10-07")
    };
    for (now, said) in [
        (utc(8, 8, 59), vec![]),
        (utc(8, 9, 0), vec![missing(8)]),
        (utc(9, 8, 59), vec![missing(8)]),
        (utc(9, 9, 0), vec![missing(8), missing(9)]),
    ] {
        w.now = now;
        assert!(matches!(w.look(), Look::Nap));
        assert_eq!(w.said, said, "{}", w.now);
    }
}

#[test]
fn latest_run_reads_only_the_nightly_run_of_this_repo() {
    let w = queueworld::ready("actions-own-only");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let step = Arc::new(AtomicUsize::new(0));
    let step_c = Arc::clone(&step);
    let own_upper = COPY.to_uppercase();
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?branch=main&status=completed&per_page=30 "
        )) {
            let body = match step_c.fetch_add(1, Ordering::Relaxed) {
                0 => json!({
                    "workflow_runs": [
                        {
                            "id": 2001,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "failure",
                            "event": "pull_request",
                            "head_repository": { "full_name": "someone/pr-watch" }
                        },
                        {
                            "id": 2002,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "success",
                            "event": "schedule",
                            "created_at": "2026-10-07T03:12:00Z",
                            "head_repository": { "full_name": own_upper }
                        }
                    ]
                }),
                1 => json!({
                    "workflow_runs": [
                        {
                            "id": 2003,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "failure",
                            "event": "pull_request",
                            "head_repository": { "full_name": COPY }
                        },
                        {
                            "id": 2004,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "success",
                            "event": "push",
                            "head_repository": { "full_name": COPY }
                        }
                    ]
                }),
                2 => json!({
                    "workflow_runs": [
                        {
                            "id": 2005,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "success",
                            "event": "workflow_dispatch",
                            "head_repository": { "full_name": COPY }
                        },
                        {
                            "id": 2002,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "success",
                            "event": "schedule",
                            "created_at": "2026-10-07T03:12:00Z",
                            "head_repository": { "full_name": COPY }
                        }
                    ]
                }),
                3 => {
                    let foreign: Vec<_> = (0..30)
                        .map(|i| {
                            json!({
                                "id": 2100 + i,
                                "head_sha": sha_json,
                                "status": "completed",
                                "conclusion": "failure",
                                "event": "pull_request",
                                "head_repository": { "full_name": "someone/pr-watch" }
                            })
                        })
                        .collect();
                    json!({ "workflow_runs": foreign })
                }
                _ => json!({
                    "workflow_runs": [
                        {
                            "id": 2201,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "failure",
                            "head_repository": { "full_name": COPY }
                        },
                        {
                            "id": 2202,
                            "head_sha": sha_json,
                            "status": "completed",
                            "conclusion": "failure",
                            "event": "schedule"
                        }
                    ]
                }),
            };
            ("200 OK", "application/json", body.to_string())
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/2002/jobs")) {
            (
                "200 OK",
                "application/json",
                r#"{"jobs":[{"id":702,"name":"macos-1","status":"completed","conclusion":"success","steps":[]},{"id":802,"name":"macos-2","status":"completed","conclusion":"success","steps":[]}]}"#.into(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/702/logs")) || first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/802/logs")) {
            (
                "200 OK",
                "text/plain",
                "2026-12-17T01:00:01Z      Summary [ 1.0s] 40 tests run: 40 passed\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let client = ActionsClient::new(&ship).with_test_options(
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_millis(10),
    );
    let log_path = w.tmp.join("own.log");
    let first_run = client
        .latest_run("", &mut |_| log_path.display().to_string())
        .unwrap();
    assert_eq!(
        first_run,
        Some(ActionsRun {
            id: "2002".into(),
            night: NIGHT,
            sha: sha.clone(),
            passed: true,
            incomplete: false,
            tests: Some(80),
            failed: vec![],
            systems: night(Answer::Silent, Answer::Silent, Answer::Green),
            log: log_path.display().to_string(),
            systems_log: systems_log(&w, &sha),
        })
    );

    let pushed = client.latest_run("", &mut |_| panic!("a pushed run is no night"));
    assert_eq!(pushed.unwrap(), None);

    let after_a_hand_run = client.latest_run("2002", &mut |_| panic!("a hand run is no night"));
    assert_eq!(
        after_a_hand_run.unwrap().map(|run| run.id),
        Some("2002".to_string()),
        "a run started by hand does not hide the night"
    );

    assert_eq!(
        client
            .latest_run("", &mut |_| panic!("foreign runs should not write log"))
            .unwrap(),
        None
    );
    assert_eq!(
        client
            .latest_run("", &mut |_| panic!(
                "incomplete metadata should not write log"
            ))
            .unwrap(),
        None
    );

    done.store(true, Ordering::Relaxed);
    server.join().unwrap();
}

#[test]
fn a_finished_linux_or_windows_test_run_of_the_same_commit_is_not_taken_for_the_release_suite() {
    let w = queueworld::ready("actions-windows-test-run");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?head_sha={sha_json}"
        )) {
            (
                "200 OK",
                "application/json",
                r#"{"workflow_runs":[{"id":1104,"status":"completed","conclusion":"success","head_branch":"windows-test/tools-x-1a2b3c4d"},{"id":1105,"status":"completed","conclusion":"success","head_branch":"linux-test/tools-x-1a2b3c4d"}]}"#
                    .into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("suite.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(1),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || false);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert!(
        matches!(&suite, ActionsSuite::Unavailable(why) if why.contains("did not start")),
        "{suite:?}"
    );
}

#[test]
fn a_failed_release_job_whose_log_cannot_be_downloaded_is_unavailable_not_cargo_failure() {
    let w = queueworld::ready("actions-failed-log-500");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?head_sha={sha_json}"
        )) {
            (
                "200 OK",
                "application/json",
                json!({
                    "workflow_runs": [{
                        "id": 3001,
                        "status": "in_progress",
                        "head_branch": RELEASE_BRANCH
                    }]
                })
                .to_string(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/3001/jobs")) {
            (
                "200 OK",
                "application/json",
                json!({
                    "jobs": [
                        {"id": 3101, "name": "macos-1", "status": "completed", "conclusion": "failure", "steps": []},
                        {"id": 3102, "name": "macos-2", "status": "completed", "conclusion": "success", "steps": []}
                    ]
                })
                .to_string(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/3101/logs")) {
            ("500 Internal Server Error", "text/plain", String::new())
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/3102/logs")) {
            (
                "200 OK",
                "text/plain",
                "2026-12-22T03:00:01Z      Summary [ 1.0s] 9 tests run: 9 passed\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("suite.log");
    let suite = ActionsClient::new(&ship)
        .with_test_options(
            Duration::from_secs(2),
            Duration::from_secs(5),
            Duration::from_millis(10),
        )
        .run_suite(&sha, &log_path.display().to_string(), &mut || false);
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert_eq!(
        suite,
        ActionsSuite::Unavailable("could not read a failed job's log".to_string())
    );
    assert!(!log_path.exists());
}

#[test]
fn a_failed_nightly_job_whose_log_returns_500_is_read_again_at_the_next_look() {
    let w = queueworld::ready("actions-nightly-failed-log-500");
    let sha = commit_file(&w.clone, "a.txt");
    let sha_json = sha.clone();
    let asked = AtomicUsize::new(0);
    let (base, done, server) = serve_http(move |first| {
        if first.starts_with(&format!(
            "GET /repos/{COPY}/actions/workflows/{WORKFLOW}/runs?branch=main"
        )) {
            let run = json!({
                "id": 3002,
                "head_sha": sha_json,
                "status": "completed",
                "conclusion": "failure",
                "event": "schedule",
                "created_at": "2026-10-07T03:12:00Z",
                "head_repository": { "full_name": COPY }
            });
            (
                "200 OK",
                "application/json",
                json!({ "workflow_runs": [run] }).to_string(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/runs/3002/jobs")) {
            (
                "200 OK",
                "application/json",
                json!({
                    "jobs": [
                        {"id": 3201, "name": "macos-1", "status": "completed", "conclusion": "failure", "steps": []},
                        {"id": 3202, "name": "macos-2", "status": "completed", "conclusion": "success", "steps": []}
                    ]
                })
                .to_string(),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/3201/logs"))
            && asked.fetch_add(1, Ordering::Relaxed) == 0
        {
            ("500 Internal Server Error", "text/plain", String::new())
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/3201/logs")) {
            (
                "200 OK",
                "text/plain",
                format!("2026-10-07T03:15:00Z {FAILS}\n"),
            )
        } else if first.starts_with(&format!("GET /repos/{COPY}/actions/jobs/3202/logs")) {
            (
                "200 OK",
                "text/plain",
                "2026-10-07T03:15:01Z      Summary [ 1.0s] 9 tests run: 9 passed\n".into(),
            )
        } else {
            panic!("unexpected request: {first}");
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    let ship = ship_for(&w);
    let log_path = w.tmp.join("night.log");
    let client = ActionsClient::new(&ship).with_test_options(
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_millis(10),
    );
    let first = client.latest_run("", &mut |_| panic!("an unread night writes no log"));
    let second = client
        .latest_run("", &mut |_| log_path.display().to_string())
        .unwrap()
        .unwrap();
    done.store(true, Ordering::Relaxed);
    server.join().unwrap();

    assert!(first.is_err());
    assert_eq!(second.id, "3002");
    assert!(!second.passed);
    assert_eq!(
        second.failed,
        ["FAIL prw::testsuite::status::the_x: left is not right"]
    );
    assert!(!second
        .failed
        .iter()
        .any(|line| line.starts_with("FAIL cargo:")));
}

#[test]
fn release_suite_restores_release_stage_and_tests_job_restores_idle() {
    use prw_dev::standing::{self, Stage, Standing};

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("suite-stage-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let release_path = dir.join("standing-queue-ship.json");
    Standing::new("queue", "queue", Stage::Release, standing::now_seconds())
        .write(&release_path)
        .unwrap();
    {
        let _scope = standing::scope(release_path.clone(), true);
        let mut w = made();
        w.actions_suite_result = Some(ActionsSuite::Passed {
            tests: 10,
            log: String::new(),
        });
        let _ = TestsJob::try_actions_suite(&mut w, "abc1234def");
        assert_eq!(Standing::read(&release_path).unwrap().stage, Stage::Release);
    }

    let job_path = dir.join("standing-tests.json");
    Standing::new("tests", "tests", Stage::Idle, standing::now_seconds())
        .write(&job_path)
        .unwrap();
    {
        let _scope = standing::scope(job_path.clone(), true);
        let mut w = made();
        w.actions_suite_result = Some(ActionsSuite::Passed {
            tests: 10,
            log: String::new(),
        });
        let _ = TestsJob::try_actions_suite(&mut w, "abc1234def");
        assert_eq!(Standing::read(&job_path).unwrap().stage, Stage::Idle);
    }
    let _ = fs::remove_dir_all(&dir);
}
