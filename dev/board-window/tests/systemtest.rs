use crate::common::serve_http;
use prw_dev::actionsapi::{EndedRun, Job};
use prw_dev::cmds::branchrun::{BranchCalls, BranchWorld};
use prw_dev::cmds::systemtest::awaited::{awaited, log_path, SessionRun};
use prw_dev::cmds::systemtest::{Asked, System, TestRun, TestWorld, Verdict};
use prw_dev::githubrun::Step;
use prw_dev::Error;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SHA: &str = "a1b2c3d4e5f6a7b8";
const FILTER: &str = "test(a_small_skill_you_deleted_stays_gone)";

const LOG: &str = "2026-12-17T06:43:18.1Z     Starting 10 tests across 3 binaries\n\
2026-12-17T06:43:20.1Z         FAIL [   0.280s] (  1/10) prw-app::all a_test_that_fails\n\
2026-12-17T06:43:21.1Z   stderr ───\n\
2026-12-17T06:43:22.1Z     thread 'a_test_that_fails' panicked at crates/app/tests/all.rs:31:5:\n\
2026-12-17T06:43:23.1Z     missing sibling binary\n\
2026-12-17T06:43:24.1Z      TIMEOUT [  60.019s] (  2/10) prw-chat members::a_test_that_hangs\n\
2026-12-17T06:43:25.1Z      Summary [  61.000s] 2 tests run: 0 passed, 2 failed, 8 skipped\n";

struct Made {
    dirty: bool,
    head: Option<String>,
    push_error: Option<String>,
    dispatch_error: Option<String>,
    drop_errors: Vec<Option<String>>,
    started: bool,
    unread_runs: bool,
    states: Vec<Option<EndedRun>>,
    polls: usize,
    stop_after: Option<usize>,
    logs: Vec<String>,
    kept: String,
    calls: Vec<String>,
    said: Vec<String>,
    clock: u64,
}

fn made() -> Made {
    Made {
        dirty: false,
        head: Some(SHA.to_string()),
        push_error: None,
        dispatch_error: None,
        drop_errors: vec![],
        started: true,
        unread_runs: false,
        states: vec![],
        polls: 0,
        stop_after: None,
        logs: vec![LOG.to_string()],
        kept: String::new(),
        calls: vec![],
        said: vec![],
        clock: 0,
    }
}

impl Made {
    fn last(&self) -> String {
        self.said.last().cloned().unwrap_or_default()
    }

    fn began(&self) -> bool {
        let start = if self.asked_check() {
            "push"
        } else {
            "dispatch"
        };
        self.calls.iter().any(|call| call.starts_with(start))
    }

    fn asked_check(&self) -> bool {
        self.calls
            .iter()
            .any(|call| call.starts_with("push") && call.contains(" ci/check/"))
    }

    fn refusal(why: Option<&String>) -> Result<(), Error> {
        why.map_or(Ok(()), |why| Err(Error::Failed(why.clone())))
    }
}

fn job(id: &str, name: &str, conclusion: &str, failed_step: &str) -> Job {
    Job {
        id: id.to_string(),
        name: name.to_string(),
        done: true,
        conclusion: conclusion.to_string(),
        steps: vec![Step {
            name: failed_step.to_string(),
            conclusion: "failure".to_string(),
        }],
    }
}

fn windows(conclusion: &str) -> EndedRun {
    EndedRun {
        conclusion: conclusion.to_string(),
        jobs: vec![job("0", "windows", conclusion, "Test")],
    }
}

impl BranchCalls for Made {
    fn head(&mut self) -> Result<String, Error> {
        self.head
            .clone()
            .ok_or_else(|| Error::Failed("the folder has no commit".to_string()))
    }
    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error> {
        self.calls.push(format!("push {sha} {branch}"));
        Self::refusal(self.push_error.as_ref())
    }
    fn drop_branch(&mut self, branch: &str) -> Result<(), Error> {
        self.calls.push(format!("drop {branch}"));
        let refused = self.drop_errors.pop().flatten();
        Self::refusal(refused.as_ref())
    }
    fn dispatch(&mut self, _workflow: &str, branch: &str, inputs: &Value) -> Result<(), Error> {
        let word = |key: &str| inputs[key].as_str().unwrap();
        self.calls.push(format!(
            "dispatch {branch} {} {}",
            word("system"),
            word("tests")
        ));
        Self::refusal(self.dispatch_error.as_ref())
    }
    fn runs(&mut self, workflow: &str, sha: &str, branch: &str) -> Result<Vec<String>, Error> {
        self.calls.push(format!("runs {workflow} {sha} {branch}"));
        if self.unread_runs {
            return Err(Error::Failed("GitHub: HTTP 502".to_string()));
        }
        let mut runs = vec!["900".to_string()];
        if self.started && self.began() {
            runs.push("901".to_string());
        }
        Ok(runs)
    }
    fn ended(&mut self, run: &str) -> Result<Option<EndedRun>, Error> {
        self.calls.push(format!("read {run}"));
        self.polls += 1;
        let at = self.polls - 1;
        Ok(self.states.get_mut(at).and_then(Option::take))
    }
    fn cancel(&mut self, run: &str) {
        self.calls.push(format!("cancel {run}"));
    }
    fn stopped(&mut self) -> bool {
        self.stop_after.is_some_and(|n| self.polls >= n)
    }
    fn pause(&mut self, seconds: u64) {
        self.clock += seconds;
    }
    fn now(&mut self) -> u64 {
        self.clock
    }
}

impl BranchWorld for Made {
    fn cloud(&mut self) -> &mut dyn BranchCalls {
        self
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

impl TestWorld for Made {
    fn dirty(&mut self) -> Result<bool, Error> {
        Ok(self.dirty)
    }
    fn log(&mut self, job: &str) -> Result<String, Error> {
        self.calls.push(format!("log {job}"));
        let at: usize = job.parse().unwrap();
        self.logs
            .get(at)
            .cloned()
            .ok_or_else(|| Error::Failed("HTTP 404".to_string()))
    }
    fn keep_logs(&mut self, logs: &str) {
        self.kept = logs.to_string();
    }
}

fn of(system: System, asked: Asked, lane: &str, folder: &str) -> TestRun {
    TestRun {
        system,
        asked,
        lane: lane.to_string(),
        folder: PathBuf::from(folder),
    }
}

fn tests() -> Asked {
    Asked::Tests(FILTER.to_string())
}

fn windows_run() -> TestRun {
    of(System::Windows, tests(), "tools", "/w/build-x")
}

fn windows_test(w: &mut Made) -> Verdict {
    windows_run().run(w)
}

fn windows_branch() -> String {
    windows_run().branch()
}

fn linux_check() -> TestRun {
    of(System::Linux, Asked::LandingCheck, "tools", "/w/build-x")
}

#[test]
fn a_green_run_says_green_and_the_branch_is_dropped_before_and_after() {
    let mut w = made();
    w.states = vec![None, Some(windows("success"))];
    w.logs = vec!["2026-12-17T06:43:18.1Z     Starting 1 tests across 1 binaries\n".to_string()];
    assert_eq!(windows_test(&mut w), Verdict::Green);
    assert_eq!(w.said.last().unwrap(), "Windows: green");
    let b = windows_branch();
    w.calls.retain(|call| !call.starts_with("runs "));
    assert_eq!(w.calls[0], format!("drop {b}"));
    assert_eq!(w.calls[1], format!("push {SHA} {b}"));
    assert_eq!(
        w.calls[2],
        format!("dispatch {b} windows test(a_small_skill_you_deleted_stays_gone)")
    );
    assert_eq!(w.calls.last().unwrap(), &format!("drop {b}"));
    assert!(w.calls.contains(&"read 901".to_string()));
    assert!(!w.calls.iter().any(|c| c.starts_with("cancel")));
}

#[test]
fn a_red_windows_run_prints_each_failed_and_hung_test_with_its_message_and_says_fails() {
    let mut w = made();
    w.states = vec![Some(windows("failure"))];
    assert_eq!(windows_test(&mut w), Verdict::Fails);
    assert!(
        w.said.contains(
            &"Windows red: prw-app::all::a_test_that_fails: missing sibling binary".to_string()
        ),
        "{:?}",
        w.said
    );
    assert!(
        w.said
            .iter()
            .any(|l| l.starts_with("Windows hung: prw-chat::members::a_test_that_hangs")),
        "{:?}",
        w.said
    );
    assert!(
        w.said.iter().any(|l| l.contains("1 fail, 1 hang")),
        "{:?}",
        w.said
    );
    assert_eq!(
        w.calls.last().unwrap(),
        &format!("drop {}", windows_branch())
    );
}

#[test]
fn a_failure_with_no_failed_test_says_its_first_error() {
    let mut w = made();
    w.states = vec![Some(windows("failure"))];
    w.logs = vec!["2026-12-17T06:43:25.1Z error: could not compile `prw-install`\n".to_string()];
    assert_eq!(windows_test(&mut w), Verdict::Fails);
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("Test: could not compile `prw-install`")),
        "{:?}",
        w.said
    );
}

#[test]
fn no_run_started_says_skipped_and_the_branch_is_dropped() {
    let mut w = made();
    w.started = false;
    windows_test(&mut w);
    assert_eq!(w.last(), "Windows: skipped, the run did not start");
    assert!(w.clock >= 100, "{}", w.clock);
    assert_eq!(
        w.calls.last().unwrap(),
        &format!("drop {}", windows_branch())
    );
    assert!(!w.calls.iter().any(|c| c.starts_with("read")));
}

#[test]
fn a_dispatch_github_refuses_says_to_rebase_onto_main_and_the_branch_is_dropped() {
    let mut w = made();
    w.dispatch_error = Some("GitHub repos/x/dispatches: HTTP 422".to_string());
    windows_test(&mut w);
    let last = w.last();
    assert!(last.starts_with("Windows: skipped, "), "{last}");
    assert!(last.contains("rebase onto main first"), "{last}");
    assert_eq!(
        w.calls.last().unwrap(),
        &format!("drop {}", windows_branch())
    );
}

#[test]
fn a_push_that_is_refused_dispatches_nothing_and_drops_the_windows_branch() {
    let mut w = made();
    w.push_error = Some("Push refused: commit abc rejected".to_string());
    windows_test(&mut w);
    let last = w.last();
    assert_eq!(last, "Windows: skipped, Push refused: commit abc rejected");
    assert!(!w.calls.iter().any(|c| c.starts_with("dispatch")));
    assert_eq!(
        w.calls.last().unwrap(),
        &format!("drop {}", windows_branch())
    );
}

#[test]
fn a_stop_cancels_the_run_and_drops_the_windows_branch() {
    let mut w = made();
    w.stop_after = Some(1);
    windows_test(&mut w);
    let last = w.last();
    assert_eq!(last, "Windows: stopped");
    assert!(w.calls.contains(&"cancel 901".to_string()), "{:?}", w.calls);
    assert_eq!(
        w.calls.last().unwrap(),
        &format!("drop {}", windows_branch())
    );
}

#[test]
fn a_run_over_its_limit_is_cancelled_and_the_branch_dropped() {
    let mut w = made();
    assert_eq!(windows_test(&mut w), Verdict::TimedOut);
    assert!(w.calls.contains(&"cancel 901".to_string()));
    assert_eq!(
        w.calls.last().unwrap(),
        &format!("drop {}", windows_branch())
    );
}

#[test]
fn uncommitted_changes_are_said_in_one_line_and_head_is_tested() {
    let mut w = made();
    w.dirty = true;
    w.states = vec![Some(windows("success"))];
    w.logs = vec![String::new()];
    windows_test(&mut w);
    assert_eq!(
        w.said.iter().filter(|l| l.contains("uncommitted")).count(),
        1,
        "{:?}",
        w.said
    );
    assert!(w
        .calls
        .contains(&format!("push {SHA} {}", windows_branch())));
}

#[test]
fn linux_with_no_filter_pushes_to_its_own_check_branch_and_dispatches_nothing() {
    let mut w = made();
    w.states = vec![
        None,
        Some(EndedRun {
            conclusion: "success".to_string(),
            jobs: vec![job("0", "lint", "success", "")],
        }),
    ];
    w.logs = vec!["Checking prw-ui\n".to_string()];
    let run = linux_check();
    let branch = run.branch();
    assert!(
        branch.starts_with("ci/check/linux-test-tools-build-x-"),
        "{branch}"
    );
    assert_eq!(run.run(&mut w), Verdict::Green);
    assert_eq!(w.said, ["Linux: green"]);
    assert_eq!(
        w.calls,
        [
            format!("drop {branch}"),
            format!("runs linux-check.yml {SHA} {branch}"),
            format!("push {SHA} {branch}"),
            format!("runs linux-check.yml {SHA} {branch}"),
            "read 901".to_string(),
            "read 901".to_string(),
            "log 0".to_string(),
            format!("drop {branch}"),
        ]
    );
    assert_eq!(w.kept, "== lint ==\nChecking prw-ui\n\n");
}

#[test]
fn linux_with_a_filter_dispatches_those_tests_on_linux_from_a_branch_no_check_starts_on() {
    let mut w = made();
    w.states = vec![Some(windows("success"))];
    w.logs = vec![String::new()];
    let run = of(System::Linux, tests(), "tools", "/w/build-x");
    let branch = run.branch();
    assert!(branch.starts_with("linux-test/tools-build-x-"), "{branch}");
    assert_eq!(run.run(&mut w), Verdict::Green);
    assert!(
        w.calls
            .contains(&format!("dispatch {branch} linux {FILTER}")),
        "{:?}",
        w.calls
    );
    assert!(
        w.calls.contains(&format!("runs rust.yml {SHA} {branch}")),
        "{:?}",
        w.calls
    );
}

#[test]
fn a_red_linux_check_names_the_failed_tests_of_each_job_and_the_errors_beside_them() {
    let mut w = made();
    w.states = vec![Some(EndedRun {
        conclusion: "failure".to_string(),
        jobs: vec![
            job("0", "linux 1", "failure", "Nextest"),
            job("1", "lint", "failure", "Clippy"),
            job("9", "board 1", "skipped", ""),
        ],
    })];
    let at = "2026-12-17T06:43:18.1Z ";
    w.logs = vec![
        format!("{LOG}{at}error: test run failed\n"),
        format!(
            "{at}error: unused variable: `x`\n{at}  --> crates/ui/src/a.rs:3:5\n{at}        FAIL [   0.007s] (  2/93) ticket-workflow::testsuite code::y\n"
        ),
    ];
    assert_eq!(linux_check().run(&mut w), Verdict::Fails);
    let named: Vec<&String> = w
        .said
        .iter()
        .filter(|line| line.starts_with("Linux red: "))
        .collect();
    assert_eq!(named.len(), 2, "{:?}", w.said);
    assert_eq!(
        named[0],
        "Linux red: prw-app::all::a_test_that_fails: missing sibling binary"
    );
    assert!(
        named[1].starts_with("Linux red: ticket-workflow::testsuite::code::y"),
        "{named:?}"
    );
    assert_eq!(
        w.said[0],
        "Linux: Clippy: unused variable: `x`, crates/ui/src/a.rs:3"
    );
    assert_eq!(w.last(), "Linux: fails");
    assert!(w.kept.contains("== linux 1 ==") && w.kept.contains("== lint =="));
    assert!(!w.calls.contains(&"log 9".to_string()), "{:?}", w.calls);
}

#[test]
fn a_stop_cancels_the_linux_check_and_drops_its_branch() {
    let mut w = made();
    w.stop_after = Some(1);
    let run = linux_check();
    assert_eq!(run.run(&mut w), Verdict::Stopped);
    assert_eq!(w.last(), "Linux: stopped");
    assert_eq!(
        w.calls[w.calls.len() - 2..],
        ["cancel 901".to_string(), format!("drop {}", run.branch())]
    );
}

#[test]
fn a_log_that_cannot_be_read_is_said_and_the_run_keeps_its_result() {
    let mut w = made();
    w.states = vec![Some(windows("failure"))];
    w.logs = vec![];
    assert_eq!(windows_test(&mut w), Verdict::Fails);
    assert!(
        w.said
            .contains(&"Windows: no log of windows: HTTP 404".to_string()),
        "{:?}",
        w.said
    );
}

#[test]
fn runs_that_cannot_be_read_before_the_push_push_nothing() {
    let mut w = made();
    w.unread_runs = true;
    assert_eq!(
        linux_check().run(&mut w),
        Verdict::Skipped("GitHub: HTTP 502".to_string())
    );
    assert!(!w.calls.iter().any(|c| c.starts_with("push")));
}

#[test]
fn a_branch_that_cannot_be_removed_is_named_and_the_run_keeps_its_result() {
    let mut w = made();
    w.states = vec![Some(windows("success"))];
    w.logs = vec![String::new()];
    w.drop_errors = vec![Some("HTTP 403".to_string()), None];
    assert_eq!(windows_test(&mut w), Verdict::Green);
    let left = format!(
        "Windows: branch {} is still on GitHub: HTTP 403",
        windows_branch()
    );
    assert_eq!(w.said, [left.as_str(), "Windows: green"]);
}

#[test]
fn an_old_branch_that_cannot_be_removed_stops_the_run_before_the_push() {
    let mut w = made();
    w.drop_errors = vec![None, Some("HTTP 403".to_string())];
    let refused = Verdict::Skipped("HTTP 403".to_string());
    assert_eq!(windows_test(&mut w), refused);
    assert!(!w.calls.iter().any(|c| c.starts_with("push")));
}

#[test]
fn a_folder_with_no_commit_is_skipped() {
    let mut w = made();
    w.head = None;
    linux_check().run(&mut w);
    assert_eq!(w.said, ["Linux: skipped, the folder has no commit"]);
}

#[test]
fn a_lane_and_folder_have_one_session_and_log_whatever_is_asked() {
    let session = |asked, lane, folder| of(System::Linux, asked, lane, folder).session();
    let one = session(Asked::LandingCheck, "tools", "/a/work");
    assert!(one.starts_with("prw-linux-test-tools-work-"), "{one}");
    assert_eq!(one, session(tests(), "tools", "/a/work"));
    let clean = session(Asked::LandingCheck, "Ru.st:1", "/w/tools.1");
    assert!(
        clean.starts_with("prw-linux-test-Ru-st-1-tools-1-"),
        "{clean}"
    );
    let dev = session(Asked::LandingCheck, "", "/w/work");
    assert!(dev.starts_with("prw-linux-test-dev-work-"), "{dev}");
    for other in [
        session(Asked::LandingCheck, "tools", "/b/work"),
        session(Asked::LandingCheck, "bugs", "/a/work"),
        of(System::Windows, tests(), "tools", "/a/work").session(),
    ] {
        assert_ne!(one, other);
        assert_ne!(
            log_path(Path::new("/t"), &one),
            log_path(Path::new("/t"), &other)
        );
    }
}

#[test]
fn a_filter_branch_starts_no_workflow_by_its_push_and_each_lane_and_folder_has_its_own() {
    for system in [System::Linux, System::Windows] {
        let branch = |lane, folder| of(system, tests(), lane, folder).branch();
        let a = branch("tools", "/w/one");
        let (b, c) = (branch("tools", "/w/two"), branch("bugs", "/w/one"));
        assert!(a != b && a != c, "{a} {b} {c}");
        assert!(System::owns_branch(&a), "{a}");
        no_push_trigger_hits(&a);
    }
}

pub fn no_push_trigger_hits(a: &str) {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    for file in std::fs::read_dir(workflows).unwrap().flatten() {
        let text = std::fs::read_to_string(file.path()).unwrap();
        let triggers = text.split("\njobs:").next().unwrap();
        for line in triggers.lines().filter(|l| l.contains("branches:")) {
            for pattern in line.split('"').skip(1).step_by(2) {
                let pattern = pattern.trim_start_matches('!');
                let hit = pattern
                    .strip_suffix("**")
                    .map_or(a == pattern, |p| a.starts_with(p));
                assert!(!hit, "{a} matches the push trigger {pattern} of {file:?}");
            }
        }
        for line in triggers.lines().filter(|l| l.trim() == "- main") {
            assert_ne!(line.trim(), a);
        }
    }
}

struct Session {
    running: bool,
    log: Option<String>,
    said: Vec<String>,
    started: u32,
    wait: bool,
}

impl SessionRun for Session {
    fn running(&mut self) -> bool {
        self.running
    }
    fn start(&mut self) {
        self.started += 1;
    }
    fn wait(&mut self) -> bool {
        self.wait
    }
    fn log(&mut self) -> Option<String> {
        self.log.clone()
    }
    fn forget(&mut self) {
        self.log = None;
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

#[test]
fn the_call_exits_0_on_green_1_on_fails_and_3_while_the_run_goes_on() {
    let session = |log: Option<&str>, wait: bool| Session {
        running: false,
        log: log.map(String::from),
        said: vec![],
        started: 0,
        wait,
    };
    assert_eq!(
        awaited(&mut session(Some("x\nWindows: green"), true), "Windows"),
        0
    );
    assert_eq!(
        awaited(
            &mut session(Some("Windows red: a\nWindows: fails"), true),
            "Windows"
        ),
        1
    );
    let mut still = session(None, false);
    assert_eq!(awaited(&mut still, "Windows"), 3);
    assert_eq!(still.started, 1);
    assert_eq!(
        still.said,
        ["Windows: still running, run the same command again to wait"]
    );
    assert_eq!(
        awaited(&mut session(Some("Windows: green"), true), "Linux"),
        1
    );
}

#[test]
fn a_call_while_the_run_goes_on_starts_no_second_one_and_reports_its_end_once() {
    let mut j = Session {
        running: true,
        log: Some("a\nLinux: green\n".to_string()),
        said: vec![],
        started: 0,
        wait: false,
    };
    assert_eq!(awaited(&mut j, "Linux"), 3);
    assert_eq!(j.started, 0);
    j.said.clear();
    j.wait = true;
    assert_eq!(awaited(&mut j, "Linux"), 0);
    assert_eq!(j.started, 0);
    assert_eq!(j.said, ["a", "Linux: green"]);
    assert_eq!(j.log, None);
}

#[test]
fn a_log_with_no_result_starts_a_new_run_and_an_end_with_none_is_never_green() {
    let mut j = Session {
        running: false,
        log: Some("Linux red: a\n".to_string()),
        said: vec![],
        started: 0,
        wait: true,
    };
    assert_eq!(awaited(&mut j, "Linux"), 1);
    assert_eq!(j.started, 1);
    assert_eq!(j.said, ["Linux: skipped, the run ended with no result"]);
}

struct OnGithub {
    root: PathBuf,
    base: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl OnGithub {
    fn new(name: &str, status: &'static str) -> OnGithub {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("systemtest-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["work", "tools"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let branches = root.join("origin.git/refs/heads/ci/check");
        let asked = Arc::new(Mutex::new(vec![]));
        let seen = Arc::clone(&asked);
        let (base, _, _) = serve_http(move |first| {
            seen.lock().unwrap().push(first.to_string());
            let pushed = fs::read_dir(&branches).is_ok_and(|mut all| all.next().is_some());
            let body = if first.contains("/workflows/linux-check.yml/runs?") {
                let runs = if pushed { r#"{"id":5}"# } else { "" };
                format!(r#"{{"workflow_runs":[{runs}]}}"#)
            } else if first.contains("/actions/runs/5/jobs?") {
                r#"{"jobs":[{"id":6,"name":"lint","status":"completed","conclusion":"success"}]}"#
                    .to_string()
            } else if first.contains("/actions/runs/5 ") {
                format!(r#"{{"status":"{status}","conclusion":"success"}}"#)
            } else {
                "Checking prw-ui".to_string()
            };
            ("200 OK", "application/json", body)
        });
        let made = OnGithub { root, base, asked };
        made.git(&["init", "-q", "--bare", "../origin.git"]);
        made.git(&["init", "-q"]);
        made.git(&["remote", "add", "origin", "../origin.git"]);
        made.git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "base",
        ]);
        made
    }

    fn git(&self, args: &[&str]) -> String {
        let ran = Command::new("git")
            .current_dir(self.root.join("work"))
            .args(args)
            .output()
            .unwrap();
        assert!(ran.status.success(), "{args:?}: {ran:?}");
        String::from_utf8_lossy(&ran.stdout).into_owned()
    }

    fn start(&self) -> Child {
        Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "linux-test"])
            .arg(self.root.join("work"))
            .arg("--here")
            .arg(self.log())
            .env("PRW_GITHUB_API", &self.base)
            .env("PRW_SECURITY_COMMAND", "/usr/bin/true")
            .env("HOME", &self.root)
            .env("PR_WATCH_DEV_HOME", self.root.join("home"))
            .env("LANE", "refactor")
            .env("PR_WATCH_TOOLS", self.root.join("tools"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    fn log(&self) -> PathBuf {
        self.root.join("linux.log")
    }

    fn asked(&self, request: &str) -> bool {
        let asked = self.asked.lock().unwrap();
        asked.iter().any(|first| first.contains(request))
    }
}

impl Drop for OnGithub {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_command_ends_green_with_its_branch_gone_and_the_whole_log_kept() {
    let github = OnGithub::new("green", "completed");
    let code = github.start().wait().unwrap().code();
    let said = fs::read_to_string(github.log()).unwrap();
    assert_eq!((code, said.as_str()), (Some(0), "Linux: green\n"));
    assert_eq!(github.git(&["ls-remote", "origin"]), "");
    let whole = fs::read_to_string(github.log().with_extension("out")).unwrap();
    assert!(whole.contains("Checking prw-ui"), "{whole}");
}

#[test]
fn sigterm_cancels_the_run_and_removes_the_branch() {
    let github = OnGithub::new("stop", "in_progress");
    let mut child = github.start();
    for _ in 0..400 {
        if github.asked("/actions/runs/5 ") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(github.asked("/actions/runs/5 "), "the run is watched");
    unsafe { libc::kill(child.id().cast_signed(), libc::SIGTERM) };
    assert_eq!(child.wait().unwrap().code(), Some(143));
    assert!(github.asked("POST ") && github.asked("/actions/runs/5/cancel "));
    assert_eq!(github.git(&["ls-remote", "origin"]), "");
    let said = fs::read_to_string(github.log()).unwrap();
    assert_eq!(said, "Linux: stopped\n");
}
