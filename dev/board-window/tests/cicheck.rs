use prw_dev::ship::cargo::Cargo;
use prw_dev::ship::cicheck::{
    CiCheck, CiOutcome, CiRunStatus, CiWorld, FIND_POLL_SECS, FIND_SECS, POLL_SECS,
};
use std::cell::{Cell, RefCell};
use std::path::Path;

struct FakeCi {
    tree: Option<String>,
    push_ok: bool,
    runs: RefCell<Vec<Option<Vec<String>>>>,
    statuses: RefCell<Vec<CiRunStatus>>,
    stopped: bool,
    now: Cell<u64>,
    pushed: RefCell<Vec<(String, String)>>,
    deleted: RefCell<Vec<String>>,
    recorded: RefCell<Vec<(String, String)>>,
    said: RefCell<Vec<String>>,
    slept: RefCell<Vec<u64>>,
}

impl FakeCi {
    fn new(tree: Option<&str>) -> Self {
        Self {
            tree: tree.map(String::from),
            push_ok: true,
            runs: RefCell::new(vec![]),
            statuses: RefCell::new(vec![]),
            stopped: false,
            now: Cell::new(1_000),
            pushed: RefCell::new(vec![]),
            deleted: RefCell::new(vec![]),
            recorded: RefCell::new(vec![]),
            said: RefCell::new(vec![]),
            slept: RefCell::new(vec![]),
        }
    }
}

impl CiWorld for FakeCi {
    fn tree_of(&self, _sha: &str) -> Option<String> {
        self.tree.clone()
    }
    fn push_ref(&self, sha: &str, branch: &str) -> bool {
        self.pushed
            .borrow_mut()
            .push((sha.to_string(), branch.to_string()));
        self.push_ok
    }
    fn delete_ref(&self, branch: &str) {
        self.deleted.borrow_mut().push(branch.to_string());
    }
    fn list_runs(&self, _sha: &str) -> Option<Vec<String>> {
        let mut runs = self.runs.borrow_mut();
        if runs.len() > 1 {
            runs.remove(0)
        } else {
            runs.first().cloned().unwrap_or(Some(vec![]))
        }
    }
    fn run_status(&self, _run_id: &str) -> CiRunStatus {
        let mut statuses = self.statuses.borrow_mut();
        if statuses.len() > 1 {
            statuses.remove(0)
        } else {
            statuses.first().cloned().unwrap_or(CiRunStatus::Running)
        }
    }
    fn record_checked(&self, sha: &str, tree: &str) -> bool {
        self.recorded
            .borrow_mut()
            .push((sha.to_string(), tree.to_string()));
        true
    }
    fn sleep(&self, seconds: u64) {
        self.slept.borrow_mut().push(seconds);
        self.now.set(self.now.get() + seconds);
    }
    fn now(&self) -> u64 {
        self.now.get()
    }
    fn stopped(&self) -> bool {
        self.stopped
    }
    fn say(&self, line: &str) {
        self.said.borrow_mut().push(line.to_string());
    }
}

#[test]
fn ci_check_pushes_polls_records_checked_and_deletes_ref() {
    let w = FakeCi::new(Some("tree123"));
    *w.runs.borrow_mut() = vec![
        Some(vec!["10".into()]),
        Some(vec!["10".into()]),
        Some(vec!["10".into(), "20".into()]),
    ];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Running, CiRunStatus::Green];
    let out = CiCheck::run(&w, "abcdef1234567");
    assert_eq!(
        out,
        CiOutcome::Green {
            tree: "tree123".into()
        }
    );
    assert_eq!(
        w.pushed.borrow().as_slice(),
        [("abcdef1234567".into(), "ci/check/abcdef1".into())]
    );
    assert_eq!(w.deleted.borrow().as_slice(), ["ci/check/abcdef1"]);
    assert_eq!(
        w.recorded.borrow().as_slice(),
        [("abcdef1234567".into(), "tree123".into())]
    );
    assert_eq!(w.slept.borrow().as_slice(), [FIND_POLL_SECS, POLL_SECS]);
}

#[test]
fn ci_check_surfaces_red_failures_and_falls_back_on_unavailable() {
    let red = FakeCi::new(Some("tree999"));
    *red.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["55".into()])];
    *red.statuses.borrow_mut() = vec![CiRunStatus::Red {
        bad: vec!["prw::x y::z".into()],
        log: "/t/ci.log".into(),
    }];
    assert_eq!(
        CiCheck::run(&red, "1122334455"),
        CiOutcome::Red {
            bad: vec!["prw::x y::z".into()],
            log: "/t/ci.log".into(),
        }
    );
    assert_eq!(red.deleted.borrow().as_slice(), ["ci/check/1122334"]);
    assert!(red.recorded.borrow().is_empty());

    let push_fail = FakeCi {
        push_ok: false,
        ..FakeCi::new(Some("tree1"))
    };
    *push_fail.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        CiCheck::run(&push_fail, "aaabbbccc"),
        CiOutcome::Unavailable(_)
    ));
    assert!(push_fail.deleted.borrow().is_empty());

    let timeout = FakeCi::new(Some("tree2"));
    *timeout.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        CiCheck::run(&timeout, "deadbeef123"),
        CiOutcome::Unavailable(_)
    ));
    assert!(timeout.now.get() >= 1_000 + FIND_SECS);
    assert_eq!(timeout.deleted.borrow().as_slice(), ["ci/check/deadbee"]);
}

#[test]
fn workflows_pin_cargo_rust_version() {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let linux = std::fs::read_to_string(workflows.join("linux-check.yml")).unwrap();
    let rust = std::fs::read_to_string(workflows.join("rust.yml")).unwrap();
    assert!(
        linux.contains(Cargo::RUST_VERSION),
        "linux-check.yml misses {}",
        Cargo::RUST_VERSION
    );
    assert!(
        rust.contains(Cargo::RUST_VERSION),
        "rust.yml misses {}",
        Cargo::RUST_VERSION
    );
    assert!(
        rust.contains("!ci/check/**"),
        "rust.yml must exclude ci/check/**"
    );
    assert!(
        linux.contains("--component rustfmt,clippy")
            && !linux.contains("--component rustfmt clippy"),
        "linux-check.yml must pass comma-separated rustup components"
    );
    assert!(
        rust.contains("--component rustfmt,clippy") && !rust.contains("--component rustfmt clippy"),
        "rust.yml must pass comma-separated rustup components"
    );
}

#[test]
fn workflows_use_public_github_runners_and_parallel_board_job() {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let linux = std::fs::read_to_string(workflows.join("linux-check.yml")).unwrap();
    let rust = std::fs::read_to_string(workflows.join("rust.yml")).unwrap();
    assert!(
        !rust.contains("self-hosted") && !rust.contains("private github.com"),
        "rust.yml still assumes private/self-hosted runners"
    );
    for runner in ["windows-latest", "ubuntu-latest", "macos-latest"] {
        assert!(rust.contains(runner), "rust.yml misses {runner}");
    }
    assert!(
        !rust.contains("if: runner.os != 'Windows'"),
        "rust.yml skips pinning RUST_VERSION on Windows"
    );
    assert!(
        rust.contains("PR_WATCH_TOOLS"),
        "rust.yml misses PR_WATCH_TOOLS"
    );
    assert!(
        linux.contains("\n  board:\n"),
        "linux-check.yml must run board checks in a separate parallel job"
    );
}
