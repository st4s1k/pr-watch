// The tests job (src/testsjob/: mod.rs, suite.rs, pick.rs) on a made-up world: a release is marked tested before its bugs are
// queued, a run the Mac slept through or a ticket session stopped does not count, a release with no checkout stays untested,
// Stop, Pause and a waiting ticket start no run, a rerun that passes queues flakes, new code starts the job again between two
// looks, the night's run is due once after 02:00, and changed files take their crates and the dependents. They were
// runner/ts/tests/testsloop.test.mjs, suite.test.mjs, testpick.test.mjs and checkout.test.mjs. Nothing real runs.
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use prw_dev::cmds::sonarcheck::Issue;
use prw_dev::ship::macwait::{Hold, MacWait};
use prw_dev::testsjob::bugs::BugWorld;
use prw_dev::testsjob::pick::{crates_of, hour_due, packages_of, plan_run, Kind, Pkg};
use prw_dev::testsjob::sonarlook::{Scan, Seen, SonarWorld};
use prw_dev::testsjob::state::Step;
use prw_dev::testsjob::suite::Ran;
use prw_dev::testsjob::vendor::{Osv, VendorWorld, Vendored};
use prw_dev::testsjob::{tests_job, tests_look, Item, JobWorld, Lock, Look, TestsWorld, NEW_CODE};
use std::collections::{BTreeSet, VecDeque};

const SHA: &str = "abc1234def5678";
const LOG: &str = "/t/sessions/suite-abc1234.log";
const FAILS: &str = "        FAIL [   0.9s] ( 3/9) prw::testsuite status::the_x\n--- STDERR ---\nthread 'status::the_x' panicked at src/a.rs:1:1:\nleft is not right\n     Summary [ 1.0s] 9 tests run: 8 passed, 1 failed";

fn at(day: i8, h: i8, m: i8) -> Zoned {
    date(2026, 10, day).at(h, m, 0, 0).to_zoned(TimeZone::system()).unwrap()
}

fn done(status: i32, text: &str) -> Ran {
    Ran::Done { status, lines: text.lines().map(String::from).collect() }
}

fn wait() -> MacWait {
    MacWait { pid: 7, since: None, folder: "/w/API-1".into(), key: Some("API-1".into()) }
}

/// The release, the marks in state/, the switches (`later`: who waits once the run ended; `stop_at`: Stop comes at that nap), what
/// each run gives in turn; and what the job did, in order
struct Made {
    now: Zoned,
    tag: String,
    tested: String,
    base: String,
    night: Option<Timestamp>,
    night_line: String,
    hour: Option<Timestamp>,
    stopped: bool,
    paused: bool,
    waits: Vec<MacWait>,
    later: Vec<MacWait>,
    stop_at: usize,
    checkouts: VecDeque<String>,
    lock: Option<Lock>,
    runs: VecDeque<Ran>,
    sleeps: VecDeque<f64>,
    files: Option<Vec<String>>,
    pkgs: Option<Vec<Pkg>>,
    codes: VecDeque<String>,
    queue: String,
    said: Vec<String>,
    calls: Vec<String>,
}

fn made() -> Made {
    Made {
        now: at(7, 14, 41),
        tag: "v1.2.3".into(),
        tested: "v1.2.2".into(),
        base: String::new(),
        night: Some(at(7, 3, 0).timestamp()),
        night_line: "0 2 * * *".into(),
        hour: None,
        stopped: false,
        paused: false,
        waits: vec![],
        later: vec![],
        stop_at: 0,
        checkouts: VecDeque::new(),
        lock: None,
        runs: VecDeque::new(),
        sleeps: VecDeque::new(),
        files: Some(vec!["crates/prw/src/a.rs".into()]),
        pkgs: Some(pkgs()),
        codes: VecDeque::new(),
        queue: String::new(),
        said: vec![],
        calls: vec![],
    }
}

fn pkgs() -> Vec<Pkg> {
    let pkg = |name: &str, deps: &[&str]| Pkg { name: name.into(), dir: format!("crates/{name}"), lib: name != "prw", deps: deps.iter().map(|d| d.to_string()).collect() };
    vec![pkg("core", &[]), pkg("prw", &["core", "serde"]), pkg("testkit", &[]), pkg("ui", &["prw"])]
}

impl Made {
    fn look(&mut self) -> Look {
        tests_look(self, &mut BTreeSet::new(), &mut Hold::default())
    }
    fn did(&self, start: &str) -> Vec<&str> {
        self.calls.iter().filter(|call| call.starts_with(start)).map(String::as_str).collect()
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
        self.calls.push(format!("state {} {tag} {detail}", step.as_str()).trim_end().to_string());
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
        Some(Seen { keys: vec![], commit: "m1".into(), at: String::new() }) // the same main: no scan
    }
    fn save_seen(&mut self, _: &Seen) {}
    fn scan(&mut self) -> Scan {
        unreachable!("the same main is not scanned")
    }
    fn issues(&mut self) -> Result<Vec<Issue>, String> {
        Ok(vec![])
    }
    fn maintainability(&mut self) -> Result<u64, String> {
        Ok(0)
    }
    fn messages(&mut self, _: &str, _: &str) -> Vec<String> {
        vec![]
    }
    fn mark_false(&mut self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn sonar_line(&mut self, _: &str) {}
}

impl VendorWorld for Made {
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), String> {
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
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, String> {
        Ok(self.later.clone())
    }
    fn newest_tag(&mut self) -> String {
        self.tag.clone()
    }
    fn commit_of(&mut self, _: &str) -> String {
        SHA.to_string()
    }
    fn tested_tag(&mut self) -> String {
        self.tested.clone()
    }
    fn tested(&mut self, tag: &str) {
        self.calls.push(format!("tested {tag}"));
        self.tested = tag.to_string();
    }
    fn base(&mut self) -> String {
        self.base.clone()
    }
    fn counted(&mut self, tag: &str) {
        self.calls.push(format!("counted {tag}"));
        self.base = tag.to_string();
    }
    fn night_ran(&mut self) -> Option<Timestamp> {
        self.night
    }
    fn night_line(&mut self) -> String {
        self.night_line.clone()
    }
    fn ran_the_night(&mut self, at: &Zoned) {
        self.calls.push("night".to_string());
        self.night = Some(at.timestamp());
    }
    fn hour_ran(&mut self) -> Option<Timestamp> {
        self.hour
    }
    fn started_the_hour(&mut self, at: Option<&Zoned>) {
        self.hour = at.map(Zoned::timestamp);
    }
    fn code(&mut self) -> String {
        if self.codes.len() > 1 { self.codes.pop_front().unwrap() } else { self.codes.front().cloned().unwrap_or_default() }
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
    fn run(&mut self, packages: Option<&[String]>, names: &[String], jobs: u32, log: &str) -> Ran {
        let scope = packages.map_or("workspace".to_string(), |p| p.join(","));
        self.calls.push(format!("run {scope} [{}] {jobs} {log}", names.join(",")));
        self.runs.pop_front().unwrap_or_else(|| done(0, "     Summary [ 1.0s] 9 tests run: 9 passed"))
    }
    fn seconds(&mut self) -> f64 {
        0.0
    }
    fn slept(&mut self) -> f64 {
        self.sleeps.pop_front().unwrap_or(0.0)
    }
    fn changed_since(&mut self, from: &str, sha: &str) -> Option<Vec<String>> {
        self.calls.push(format!("diff {from}..{sha}"));
        self.files.clone()
    }
    fn packages(&mut self) -> Option<Vec<Pkg>> {
        self.pkgs.clone()
    }
}

// testsloop.test.mjs: "tested" first, so a step after it that fails never runs the suite again
#[test]
fn a_release_is_marked_tested_before_its_bugs_are_queued() {
    let mut w = made();
    w.runs = VecDeque::from([done(100, FAILS), done(100, FAILS)]);
    assert!(matches!(w.look(), Look::Nap));
    let order = ["tested v1.2.3", "state failed v1.2.3", "state failed v1.2.3 prw::testsuite::status::the_x", "add bug-prw-testsuite-status-the-x tests", "state queued v1.2.3 prw::testsuite::status::the_x", "counted v1.2.3", "vendor", "sonar"];
    let after: Vec<&str> = w.calls.iter().skip_while(|call| *call != "tested v1.2.3").map(String::as_str).collect();
    assert_eq!(after, order);
    assert_eq!(w.did("run"), ["run prw,ui [] 4 /t/sessions/suite-abc1234.log", "run workspace [prw::testsuite::status::the_x] 4 /t/sessions/suite-abc1234.log.rerun"]);
    let said = [
        "tests v1.2.3: the changed files' tests (1 file since v1.2.2: prw ui), beside the builds",
        "  changed tests abc1234 (0 min): failed prw - rerunning 1, 4 at a time · Ran 9 tests",
        "    FAIL prw::testsuite::status::the_x: left is not right",
        "  rerun failed too (see /t/sessions/suite-abc1234.log.rerun)",
        "    FAIL prw::testsuite::status::the_x: left is not right",
        "  tests v1.2.3: prw::testsuite::status::the_x: tests place 1 of 1",
    ];
    assert_eq!(w.said, said);
    w.calls.clear();
    assert!(matches!(w.look(), Look::Nap)); // tested, and no night's run is due: nothing runs
    assert_eq!(w.calls, ["state idle"]);
}

// suite.test.mjs and testsloop.test.mjs: a lid closed mid-run fails tests that are fine; a ticket session comes first
#[test]
fn a_run_the_mac_slept_through_or_yielded_does_not_count() {
    let mut w = made();
    w.runs = VecDeque::from([done(100, FAILS)]);
    w.sleeps = VecDeque::from([10.0, 100.0]); // 90 s of sleep during the run
    assert!(matches!(w.look(), Look::Again));
    assert_eq!(w.said.last().unwrap(), "  changed tests abc1234: the Mac slept during the run: it does not count, run again");
    assert_eq!((w.tested.as_str(), w.did("add").len(), w.did("tested").len()), ("v1.2.2", 0, 0));

    let mut w = made();
    w.runs = VecDeque::from([Ran::Yielded(vec![wait()])]);
    assert!(matches!(w.look(), Look::Hold));
    assert_eq!(w.said.last().unwrap(), "tests v1.2.3: yielded: API-1 waits for the Mac; this release runs again after");
    assert_eq!((w.tested.as_str(), w.calls.last().unwrap().as_str()), ("v1.2.2", "state idle"));
    assert!(matches!(w.look(), Look::Nap | Look::Hold)); // the same release runs again
    assert_eq!(w.did("run").len(), 2);

    let mut w = made(); // the rerun slept through: no bugs from it either
    w.runs = VecDeque::from([done(100, FAILS), done(100, FAILS)]);
    w.sleeps = VecDeque::from([0.0, 0.0, 61.0]);
    assert!(matches!(w.look(), Look::Again));
    assert_eq!(w.said.last().unwrap(), "  changed tests abc1234: the Mac slept during the rerun: it does not count, run again");
}

// testsloop.test.mjs and checkout.test.mjs
#[test]
fn no_checkout_keeps_the_release_untested_and_says_so_once() {
    let mut w = made();
    w.checkouts = VecDeque::from(["fatal: bad object".to_string(), "fatal: bad object".to_string()]);
    let (mut told, mut hold) = (BTreeSet::new(), Hold::default());
    assert!(matches!(tests_look(&mut w, &mut told, &mut hold), Look::Nap));
    assert!(matches!(tests_look(&mut w, &mut told, &mut hold), Look::Nap));
    assert_eq!(w.said, ["tests v1.2.3: no checkout, trying again: fatal: bad object"]); // once a tag
    assert_eq!((w.tested.as_str(), w.did("run").len()), ("v1.2.2", 0));
    assert!(matches!(tests_look(&mut w, &mut told, &mut hold), Look::Nap)); // checked out now: it runs
    assert_eq!((w.tested.as_str(), told.is_empty()), ("v1.2.3", true));

    let locked = "fatal: Unable to create '/w/test/.git/index.lock': File exists.";
    let mut w = made();
    w.checkouts = VecDeque::from([locked.to_string()]);
    w.lock = Some(Lock { minutes: 12, held: false });
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.said[0], "tests v1.2.3: removed an index.lock of 12 min in ../pr-watch-work/test that no git held");
    assert_eq!((w.did("unlock").len(), w.did("checkout").len(), w.tested.as_str()), (1, 2, "v1.2.3"));
    for lock in [Lock { minutes: 12, held: true }, Lock { minutes: 9, held: false }] {
        let mut w = made(); // a git still at work, or a lock too young: it stays
        w.checkouts = VecDeque::from([locked.to_string()]);
        w.lock = Some(lock);
        w.look();
        assert_eq!((w.did("unlock").len(), w.tested.as_str()), (0, "v1.2.2"));
    }
}

// testsloop.test.mjs
#[test]
fn stop_pause_and_a_waiting_ticket_start_no_run() {
    let mut w = made();
    w.stopped = true;
    assert!(matches!(w.look(), Look::Stopped));
    assert_eq!((w.calls.clone(), w.said.clone()), (vec!["state off".to_string()], vec!["tests: stopped by you".to_string()]));

    let mut w = made();
    w.paused = true;
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, ["state paused v1.2.3"]);

    let mut w = made();
    w.waits = vec![wait()];
    assert!(matches!(w.look(), Look::Hold));
    assert_eq!(w.calls, ["state idle"]);

    let mut w = made();
    w.tag = String::new(); // no release yet
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, ["state idle"]);

    let mut w = made(); // a ticket that waits once the run ended skips the SonarQube look, never the bundled files'
    w.later = vec![wait()];
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!((w.did("vendor").len(), w.did("sonar").len(), w.tested.as_str()), (1, 0, "v1.2.3"));
}

// suite.test.mjs: a flake under load is a bug of its own, the release passes
#[test]
fn a_rerun_that_passes_queues_flakes_and_one_that_fails_queues_bugs() {
    let mut w = made();
    w.runs = VecDeque::from([done(100, FAILS), done(0, "     Summary [ 1.0s] 1 test run: 1 passed")]);
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.did("flaky"), ["flaky 2026-10-07 14:41 abc1234 prw::testsuite::status::the_x"]);
    assert_eq!(w.did("add"), ["add flaky-prw-testsuite-status-the-x tests"]);
    assert!(w.said.contains(&"  rerun passed: flakes under load".to_string()) && w.said.contains(&"tests v1.2.3: passed".to_string()));
    assert_eq!(w.did("state"), ["state running v1.2.3 changed", "state passed v1.2.3"]);

    let mut w = made(); // a build error names no test: its first error line is the failure
    w.runs = VecDeque::from([done(101, "   Compiling prw\nerror[E0425]: cannot find value `x`\nwarning: later")]);
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.said[1], "  changed tests abc1234: error[E0425]: cannot find value `x` (see /t/sessions/suite-abc1234.log)");
    assert_eq!(w.did("run").len(), 1);
    assert_eq!(w.did("state"), ["state running v1.2.3 changed", "state failed v1.2.3", "state failed v1.2.3 cargo", "state queued v1.2.3 cargo"]);
    assert_eq!(w.did("add"), ["add bug-cargo tests"]); // the build error is one item

    let mut w = made(); // the rerun ran no test: the full run's failures stand
    w.runs = VecDeque::from([done(100, FAILS), done(101, "error: could not compile `prw`")]);
    w.look();
    assert!(w.said.contains(&"  the rerun ran no test (error: could not compile `prw`): the full run's failures stand".to_string()));
    assert_eq!(w.did("add"), ["add bug-prw-testsuite-status-the-x tests"]);

    let mut w = made(); // no test covers the changed files: passed, nothing run
    w.files = Some(vec!["bin/x.sh".into()]);
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.said, ["tests v1.2.3: the changed files' tests (1 file since v1.2.2), beside the builds", "  changed tests abc1234: no test covers the changed files", "tests v1.2.3: passed"]);
    assert_eq!(w.did("run").len(), 0);
}

// testsloop.test.mjs: a tools ship changed its code; never mid-run
#[test]
fn new_code_starts_the_job_again_between_two_looks() {
    let mut w = made();
    w.codes = VecDeque::from(["one".to_string(), "two".to_string()]);
    tests_job(&mut w);
    assert_eq!(w.said.last().unwrap(), NEW_CODE);
    assert_eq!(w.calls.last().unwrap(), "again");
    assert_eq!((w.did("run").len(), w.did("nap").len(), w.tested.as_str()), (1, 0, "v1.2.3")); // the run under way finished first

    let mut w = made(); // the same code: a nap of 2 min between two looks, until Stop
    w.tested = "v1.2.3".into();
    w.stop_at = 2;
    tests_job(&mut w);
    assert_eq!(w.calls, ["state idle", "nap 120", "state idle", "nap 120", "state off"]);
    assert_eq!(w.said, ["tests: stopped by you"]);

    let mut w = made(); // while a ticket session waits: a look every 10 s
    w.waits = vec![wait()];
    w.stop_at = 1;
    tests_job(&mut w);
    assert_eq!(w.calls, ["state idle", "nap 10", "state off"]);
}

// testpick.test.mjs (the 02:00 cases are tests/jobclock.rs's)
#[test]
fn the_night_run_is_due_once_after_two() {
    let mut w = made(); // on the newest release, tested or not
    w.tested = "v1.2.3".into();
    w.night = Some(at(6, 3, 0).timestamp());
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.said, ["tests v1.2.3: the full suite, the night's run, beside the builds", "  suite abc1234: ALL CHECKS PASSED (Ran 9 tests) · 0 min", "tests v1.2.3: passed"]);
    assert_eq!(w.did("run"), ["run workspace [] 4 /t/sessions/suite-abc1234.log"]);
    assert_eq!(w.did("state"), ["state running v1.2.3 nightly", "state passed v1.2.3"]);
    assert_eq!(w.did("night").len(), 1);
    w.calls.clear();
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.calls, ["state idle"]); // once a night

    let mut w = made(); // nothing tested yet: no release to diff against
    w.tested = String::new();
    w.look();
    assert_eq!(w.said[0], "tests v1.2.3: the full suite, the night's run, beside the builds");
}

// testpick.test.mjs
#[test]
fn changed_files_take_their_crates_and_the_dependents() {
    let files = |list: &[&str]| list.iter().map(|f| f.to_string()).collect::<Vec<_>>();
    let all = pkgs();
    assert_eq!(crates_of(&files(&["crates/core/src/lib.rs"]), Some(&all)), Some(files(&["core", "prw", "ui"]))); // as far as they go
    assert_eq!(crates_of(&files(&["crates/ui/src/a.rs", "README.txt"]), Some(&all)), Some(files(&["ui"])));
    assert_eq!(crates_of(&files(&["dashboard/app.js", "bin/release.sh", "README.md"]), Some(&all)), Some(files(&["prw", "ui"]))); // what prw's tests read
    assert_eq!(crates_of(&files(&["dev/notes/a.md"]), Some(&all)), Some(vec![]));
    assert_eq!(crates_of(&files(&["Cargo.lock"]), Some(&all)), None); // the whole workspace
    assert_eq!(crates_of(&files(&["crates/new/src/lib.rs"]), Some(&all)), None); // a file in no package
    assert_eq!(crates_of(&files(&["crates/core/a.rs"]), None), None);

    let metadata = r#"{"packages":[{"name":"prw","manifest_path":"/w/test/crates/prw/Cargo.toml","targets":[{"kind":["bin"]},{"kind":["test"]}],"dependencies":[{"name":"core"},{"name":"serde"}]},{"name":"core","manifest_path":"/w/test/crates/core/Cargo.toml","targets":[{"kind":["lib"]}],"dependencies":[]}]}"#;
    let read = packages_of(metadata, std::path::Path::new("/w/test")).unwrap(); // cargo metadata's words, as pick.rs reads them
    assert_eq!(read, [Pkg { name: "prw".into(), dir: "crates/prw".into(), lib: false, deps: files(&["core", "serde"]) }, Pkg { name: "core".into(), dir: "crates/core".into(), lib: true, deps: vec![] }]);
    assert!(packages_of("error: no workspace", std::path::Path::new("/w/test")).is_none());

    let mut w = made();
    w.base = "v1.2.1".into(); // .changed-since counts, not the last tag tested
    let plan = plan_run(&mut w, SHA, "v1.2.1", false);
    assert_eq!((plan.kind, plan.packages.clone(), plan.said.as_str()), (Kind::Changed, Some(files(&["prw", "ui"])), "the changed files' tests (1 file since v1.2.1: prw ui)"));
    assert_eq!(w.calls, ["diff v1.2.1..abc1234def5678"]);
    w.files = None;
    let plan = plan_run(&mut w, SHA, "v1.2.1", false);
    assert_eq!((plan.packages, plan.said.as_str()), (None, "the changed files' tests (git could not tell what changed since v1.2.1: the whole workspace)"));
    w.files = Some(files(&["crates/core/a.rs", "crates/ui/b.rs"]));
    w.pkgs = None;
    assert_eq!(plan_run(&mut w, SHA, "v1.2.1", false).said, "the changed files' tests (2 files since v1.2.1: the whole workspace)");
    assert_eq!(plan_run(&mut w, SHA, "v1.2.1", true).kind, Kind::Nightly);

    let mut w = made(); // a look counts from .changed-since when there is one: the release whose failures were queued
    w.base = "v1.2.0".into();
    w.look();
    assert_eq!(w.said[0], "tests v1.2.3: the changed files' tests (1 file since v1.2.0: prw ui), beside the builds");
}

#[test]
fn the_night_run_follows_its_line() {
    let mut w = made(); // the newest release is tested; the last night's run ended at 02:30
    w.tested = "v1.2.3".into();
    w.night = Some(at(7, 2, 30).timestamp());
    assert!(matches!(w.look(), Look::Nap));
    assert!(w.did("night").is_empty(), "the 02:00 line ran at 02:30: the next is tomorrow");
    w.night_line = "0 3 * * *".into();
    assert!(matches!(w.look(), Look::Nap));
    assert_eq!(w.did("night").len(), 1, "a 03:00 line has passed since 02:30");
    let mut off = made(); // never ran, line off
    off.tested = "v1.2.3".into();
    off.night = None;
    off.night_line = String::new();
    off.look();
    assert!(off.did("night").is_empty(), "an empty line is Off: no night run");
}

#[test]
fn the_hour_gap_is_59_and_61_minutes_none_ever_and_across_midnight() {
    let at_s = |d: i8, h: i8, m: i8| at(d, h, m).timestamp();
    let now = at(7, 15, 0);
    assert!(!hour_due(&now, Some(at_s(7, 14, 1)))); // 59 min
    assert!(hour_due(&now, Some(at_s(7, 13, 59)))); // 61 min
    assert!(hour_due(&now, None));
    assert!(!hour_due(&at(8, 0, 20), Some(at_s(7, 23, 30)))); // 50 min across midnight
    assert!(hour_due(&at(8, 0, 40), Some(at_s(7, 23, 30)))); // 70 min
}

#[test]
fn a_release_waits_for_the_hour_and_the_night_run_does_not() {
    let mut w = made();
    w.hour = Some(at(7, 14, 0).timestamp()); // a run started 41 min ago
    assert!(matches!(w.look(), Look::Nap));
    assert!(w.did("run").is_empty() && w.did("checkout").is_empty(), "no run inside the hour: {:?}", w.calls);
    assert!(w.said.iter().any(|line| line.starts_with("tests v1.2.3: waits")));
    w.now = at(7, 15, 1); // the hour is over: the newest tag runs
    w.runs.push_back(done(0, "Summary [ 1.0s] 9 tests run: 9 passed"));
    w.look();
    assert_eq!(w.tested, "v1.2.3");
    assert_eq!(w.hour, Some(at(7, 15, 1).timestamp()), "the start is kept");
    let mut n = made(); // the night's run is due, a run started 10 min ago
    n.tested = "v1.2.3".into();
    n.night = Some(at(6, 2, 30).timestamp());
    n.hour = Some(at(7, 14, 31).timestamp());
    n.runs.push_back(done(0, "Summary [ 1.0s] 9 tests run: 9 passed"));
    n.look();
    assert_eq!(n.did("night").len(), 1);
}
