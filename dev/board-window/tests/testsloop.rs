use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::cmds::sonarcheck::Issue;
use prw_dev::ship::macwait::{Hold, MacWait};
use prw_dev::ship::suite::Suite;
use prw_dev::testsjob::bugs::BugWorld;
use prw_dev::testsjob::item::Item;
use prw_dev::testsjob::lock::Lock;
use prw_dev::testsjob::sonarlook::{Scan, Seen, SonarWorld};
use prw_dev::testsjob::state::Step;
use prw_dev::testsjob::suite::Ran;
use prw_dev::testsjob::vendor::{Osv, VendorWorld, Vendored};
use prw_dev::testsjob::{JobWorld, Look, TestsJob, TestsWorld, NEW_CODE};
use prw_dev::Error;
use std::collections::VecDeque;

const SHA: &str = "abc1234def5678";
const LOG: &str = "/t/sessions/suite-abc1234.log";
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
}

impl SonarWorld for Made {
    fn main_commit(&mut self) -> String {
        self.calls.push("sonar".to_string());
        "m1".to_string()
    }
    fn seen(&mut self) -> Option<Seen> {
        Some(Seen {
            keys: vec![],
            commit: "m1".into(),
            at: String::new(),
        })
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

impl VendorWorld for Made {
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), Error> {
        self.calls.push("vendor".to_string());
        Ok((vec![], vec![]))
    }
    fn osv(&mut self, _: &str) -> Osv {
        Osv::Missing
    }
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
}

#[test]
fn the_tests_job_runs_no_suite_of_its_own() {
    let mut w = made();
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, ["scanned v1.2.3", "vendor", "sonar"]);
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
    assert!(matches!(ended, Suite::Red { .. }));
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
    assert_eq!(
        (
            w.did("vendor").len(),
            w.did("sonar").len(),
            w.scanned.as_str()
        ),
        (1, 0, "v1.2.3")
    );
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
            failed: vec!["FAIL cargo: error[E0425]: cannot find value `x`".to_string()]
        }
    );
    assert_eq!(
        w.said[1],
        "  suite abc1234: error[E0425]: cannot find value `x` (see /t/sessions/suite-abc1234.log)"
    );
    assert_eq!(w.did("run").len(), 1);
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
    use prw_dev::reader::jobs::{walk, Ran as WalkRan};

    let disk_full = vec![
        "2026-12-05 21:00 tests main abc1234: the full suite, for the release".to_string(),
        "2026-12-05 21:05 tests main abc1234: disk full, main disk 3 GB free".to_string(),
    ];
    let (runs, job) = walk(&disk_full);
    assert_eq!(runs.len(), 1);
    assert!(!runs[0].is_open());
    assert_eq!(runs[0].state, WalkRan::Idle);
    assert!(job.contains(&1));

    let slept = vec![
        "2026-12-05 21:00 tests main abc1234: the full suite, for the release".to_string(),
        "2026-12-05 21:05   suite abc1234: the Mac slept during the run: it does not count, run again".to_string(),
        "2026-12-05 21:05 tests main abc1234: the Mac slept".to_string(),
    ];
    let (runs, job) = walk(&slept);
    assert_eq!(runs.len(), 1);
    assert!(!runs[0].is_open());
    assert_eq!(runs[0].state, WalkRan::Idle);
    assert!(job.contains(&2));
}
