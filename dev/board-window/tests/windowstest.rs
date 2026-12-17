use prw_dev::cmds::linuxtest::{awaited_as, LinuxJob};
use prw_dev::cmds::systemsrun::Step;
use prw_dev::cmds::windowstest::{
    branch_name, windows_test, JobState, WindowsWorld, BRANCH_PREFIX,
};
use prw_dev::Error;
use std::path::Path;

const SHA: &str = "a1b2c3d4e5f6a7b8";

const LOG: &str = "2026-12-17T06:43:18.1Z     Starting 10 tests across 3 binaries\n\
2026-12-17T06:43:20.1Z         FAIL [   0.280s] (  1/10) prw-app::all a_test_that_fails\n\
2026-12-17T06:43:21.1Z   stderr ───\n\
2026-12-17T06:43:22.1Z     thread 'a_test_that_fails' panicked at crates/app/tests/all.rs:31:5:\n\
2026-12-17T06:43:23.1Z     missing sibling binary\n\
2026-12-17T06:43:24.1Z      TIMEOUT [  60.019s] (  2/10) prw-chat members::a_test_that_hangs\n\
2026-12-17T06:43:25.1Z      Summary [  61.000s] 2 tests run: 0 passed, 2 failed, 8 skipped\n";

struct Made {
    dirty: bool,
    head: String,
    push_error: Option<String>,
    dispatch_error: Option<String>,
    started: bool,
    states: Vec<Option<JobState>>,
    polls: usize,
    stop_after: Option<usize>,
    log: String,
    calls: Vec<String>,
    said: Vec<String>,
    clock: u64,
}

fn made() -> Made {
    Made {
        dirty: false,
        head: SHA.to_string(),
        push_error: None,
        dispatch_error: None,
        started: true,
        states: vec![],
        polls: 0,
        stop_after: None,
        log: LOG.to_string(),
        calls: vec![],
        said: vec![],
        clock: 0,
    }
}

fn done(conclusion: &str) -> JobState {
    JobState {
        id: "77".to_string(),
        done: true,
        conclusion: conclusion.to_string(),
        steps: vec![Step {
            name: "Test".to_string(),
            conclusion: "failure".to_string(),
        }],
    }
}

fn running() -> JobState {
    JobState {
        id: "77".to_string(),
        done: false,
        conclusion: String::new(),
        steps: vec![],
    }
}

impl WindowsWorld for Made {
    fn head(&mut self) -> String {
        self.head.clone()
    }
    fn dirty(&mut self) -> bool {
        self.dirty
    }
    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error> {
        self.calls.push(format!("push {sha} {branch}"));
        self.push_error
            .clone()
            .map_or(Ok(()), |why| Err(Error::Failed(why)))
    }
    fn drop_branch(&mut self, branch: &str) {
        self.calls.push(format!("drop {branch}"));
    }
    fn dispatch(&mut self, branch: &str, tests: &str) -> Result<(), Error> {
        self.calls.push(format!("dispatch {branch} {tests}"));
        self.dispatch_error
            .clone()
            .map_or(Ok(()), |why| Err(Error::Failed(why)))
    }
    fn runs(&mut self, _branch: &str) -> Vec<String> {
        if self.calls.iter().any(|c| c.starts_with("dispatch")) && self.started {
            vec!["900".to_string(), "901".to_string()]
        } else {
            vec!["900".to_string()]
        }
    }
    fn job(&mut self, run: &str) -> Option<JobState> {
        self.calls.push(format!("job {run}"));
        self.polls += 1;
        let at = self.polls - 1;
        let last = self.states.len().saturating_sub(1);
        self.states
            .get_mut(at.min(last))
            .and_then(Option::take)
            .or_else(|| Some(running()))
    }
    fn log(&mut self, job: &str) -> String {
        self.calls.push(format!("log {job}"));
        self.log.clone()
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
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

fn run(w: &mut Made) -> String {
    windows_test(
        w,
        "tools",
        Path::new("/w/build-x"),
        "test(a_small_skill_you_deleted_stays_gone)",
    )
}

fn branch() -> String {
    branch_name("tools", Path::new("/w/build-x"))
}

#[test]
fn a_green_run_says_green_and_the_branch_is_dropped_before_and_after() {
    let mut w = made();
    w.states = vec![Some(running()), Some(done("success"))];
    w.log = "2026-12-17T06:43:18.1Z     Starting 1 tests across 1 binaries\n".to_string();
    assert_eq!(run(&mut w), "Windows: green");
    assert_eq!(w.said.last().unwrap(), "Windows: green");
    let b = branch();
    assert_eq!(w.calls[0], format!("drop {b}"));
    assert_eq!(w.calls[1], format!("push {SHA} {b}"));
    assert_eq!(
        w.calls[2],
        format!("dispatch {b} test(a_small_skill_you_deleted_stays_gone)")
    );
    assert_eq!(w.calls.last().unwrap(), &format!("drop {b}"));
    assert!(w.calls.contains(&"job 901".to_string()));
    assert!(!w.calls.iter().any(|c| c.starts_with("cancel")));
}

#[test]
fn a_red_run_prints_each_failed_and_hung_test_with_its_message_and_says_fails() {
    let mut w = made();
    w.states = vec![Some(done("failure"))];
    assert_eq!(run(&mut w), "Windows: fails");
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
    assert_eq!(w.calls.last().unwrap(), &format!("drop {}", branch()));
}

#[test]
fn a_failure_with_no_failed_test_says_its_first_error() {
    let mut w = made();
    w.states = vec![Some(done("failure"))];
    w.log = "2026-12-17T06:43:25.1Z error: could not compile `prw-install`\n".to_string();
    assert_eq!(run(&mut w), "Windows: fails");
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
    assert_eq!(run(&mut w), "Windows: skipped, the run did not start");
    assert!(w.clock >= 100, "{}", w.clock);
    assert_eq!(w.calls.last().unwrap(), &format!("drop {}", branch()));
    assert!(!w.calls.iter().any(|c| c.starts_with("job")));
}

#[test]
fn a_dispatch_github_refuses_says_to_rebase_onto_main_and_the_branch_is_dropped() {
    let mut w = made();
    w.dispatch_error = Some("GitHub repos/x/dispatches: HTTP 422".to_string());
    let last = run(&mut w);
    assert!(last.starts_with("Windows: skipped, "), "{last}");
    assert!(last.contains("rebase onto main first"), "{last}");
    assert_eq!(w.calls.last().unwrap(), &format!("drop {}", branch()));
}

#[test]
fn a_push_that_is_refused_dispatches_nothing_and_drops_the_branch() {
    let mut w = made();
    w.push_error = Some("Push refused: commit abc rejected".to_string());
    let last = run(&mut w);
    assert_eq!(last, "Windows: skipped, Push refused: commit abc rejected");
    assert!(!w.calls.iter().any(|c| c.starts_with("dispatch")));
    assert_eq!(w.calls.last().unwrap(), &format!("drop {}", branch()));
}

#[test]
fn a_stop_cancels_the_run_and_drops_the_branch() {
    let mut w = made();
    w.stop_after = Some(1);
    let last = run(&mut w);
    assert_eq!(last, "Windows: stopped");
    assert!(w.calls.contains(&"cancel 901".to_string()), "{:?}", w.calls);
    assert_eq!(w.calls.last().unwrap(), &format!("drop {}", branch()));
}

#[test]
fn a_run_over_its_limit_is_cancelled_and_the_branch_dropped() {
    let mut w = made();
    assert_eq!(run(&mut w), "Windows: timed out");
    assert!(w.calls.contains(&"cancel 901".to_string()));
    assert_eq!(w.calls.last().unwrap(), &format!("drop {}", branch()));
}

#[test]
fn uncommitted_changes_are_said_in_one_line_and_head_is_tested() {
    let mut w = made();
    w.dirty = true;
    w.states = vec![Some(done("success"))];
    w.log = String::new();
    run(&mut w);
    assert_eq!(
        w.said.iter().filter(|l| l.contains("uncommitted")).count(),
        1,
        "{:?}",
        w.said
    );
    assert!(w.calls.contains(&format!("push {SHA} {}", branch())));
}

#[test]
fn the_branch_is_not_ci_not_main_and_each_lane_and_folder_has_its_own() {
    let a = branch_name("tools", Path::new("/w/one"));
    let b = branch_name("tools", Path::new("/w/two"));
    let c = branch_name("bugs", Path::new("/w/one"));
    assert!(
        a.starts_with(BRANCH_PREFIX) && a != b && a != c,
        "{a} {b} {c}"
    );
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

struct Job {
    running: bool,
    log: Option<String>,
    said: Vec<String>,
    started: u32,
    wait: bool,
}

impl LinuxJob for Job {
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
    let job = |log: Option<&str>, wait: bool| Job {
        running: false,
        log: log.map(String::from),
        said: vec![],
        started: 0,
        wait,
    };
    assert_eq!(
        awaited_as(&mut job(Some("x\nWindows: green"), true), "Windows"),
        0
    );
    assert_eq!(
        awaited_as(
            &mut job(Some("Windows red: a\nWindows: fails"), true),
            "Windows"
        ),
        1
    );
    let mut still = job(None, false);
    assert_eq!(awaited_as(&mut still, "Windows"), 3);
    assert_eq!(still.started, 1);
    assert_eq!(
        still.said,
        ["Windows: still running, run the same command again to wait"]
    );
    assert_eq!(
        awaited_as(&mut job(Some("Windows: green"), true), "Linux"),
        1
    );
}
