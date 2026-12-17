use prw_dev::cmds::systemsrun::COPY;
use prw_dev::errors::runner::RunnerErrors;
use prw_dev::ship::cargo::Cargo;
use prw_dev::ship::cicheck::{
    CiCheck, CiOutcome, CiRunStatus, CiUnavailable, CiWorld, FIND_POLL_SECS, FIND_SECS, POLL_SECS,
    SHIP_BRANCH, TRAIN_BRANCH,
};
use prw_dev::ship::ciworld::RealCi;
use prw_dev::ship::world::Real;
use std::cell::{Cell, RefCell};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

struct FakeCi {
    tree: Option<String>,
    push_ok: bool,
    runs: RefCell<Vec<Option<Vec<String>>>>,
    statuses: RefCell<Vec<CiRunStatus>>,
    stopped: bool,
    in_flight: bool,
    now: Cell<u64>,
    pushed: RefCell<Vec<(String, String)>>,
    recorded: RefCell<Vec<(String, String)>>,
    said: RefCell<Vec<String>>,
    slept: RefCell<Vec<u64>>,
    unavailable: RefCell<Option<CiUnavailable>>,
}

impl FakeCi {
    fn new(tree: Option<&str>) -> Self {
        Self {
            tree: tree.map(String::from),
            push_ok: true,
            runs: RefCell::new(vec![]),
            statuses: RefCell::new(vec![]),
            stopped: false,
            in_flight: false,
            now: Cell::new(1_000),
            pushed: RefCell::new(vec![]),
            recorded: RefCell::new(vec![]),
            said: RefCell::new(vec![]),
            slept: RefCell::new(vec![]),
            unavailable: RefCell::new(None),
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
    fn train_in_flight(&self) -> bool {
        self.in_flight
    }
    fn unavailable_streak(&self) -> u32 {
        self.unavailable.borrow().as_ref().map_or(0, |u| u.streak)
    }
    fn record_unavailable(&self, streak: u32, why: &str) {
        *self.unavailable.borrow_mut() = Some(CiUnavailable {
            streak,
            why: why.to_string(),
            time: jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string(),
        });
    }
    fn clear_unavailable(&self) {
        *self.unavailable.borrow_mut() = None;
    }
}

#[test]
fn an_unavailable_ci_logs_why_and_a_train_in_flight_keeps_its_branch() {
    let w = FakeCi {
        in_flight: true,
        push_ok: false,
        ..FakeCi::new(Some("tree1"))
    };
    *w.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        CiCheck::run(&w, "aaabbbccc"),
        CiOutcome::Unavailable(_)
    ));
    assert_eq!(w.pushed.borrow()[0].1, SHIP_BRANCH);
    let said = w.said.borrow().last().cloned().unwrap();
    assert!(
        said.contains("Linux CI unavailable: could not push ci/check/ship"),
        "{said}"
    );
    let now = jiff::Zoned::now();
    let log = [format!(
        "{} [refactor] {said}",
        now.strftime("%Y-%m-%d %H:%M")
    )];
    assert_eq!(
        prw_dev::reader::lanes::not_applied(&log, now.timestamp()),
        []
    );
}

#[test]
fn ci_unavailable_reports_error_on_second_consecutive_and_resets_on_green_or_red() {
    let w = FakeCi {
        push_ok: false,
        ..FakeCi::new(Some("tree1"))
    };
    *w.runs.borrow_mut() = vec![Some(vec![])];
    let errors_now = |w: &FakeCi| {
        let data = serde_json::json!({ "ci_unavailable": *w.unavailable.borrow() });
        RunnerErrors::of(&data, &jiff::Zoned::now())
    };

    assert!(matches!(
        CiCheck::run(&w, "aaa1111"),
        CiOutcome::Unavailable(_)
    ));
    assert_eq!(w.unavailable_streak(), 1);
    assert_eq!(errors_now(&w), Vec::<serde_json::Value>::new());

    assert!(matches!(
        CiCheck::run(&w, "bbb2222"),
        CiOutcome::Unavailable(_)
    ));
    assert_eq!(w.unavailable_streak(), 2);
    let rows = errors_now(&w);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0]["message"]
            .as_str()
            .unwrap_or("")
            .contains("Linux CI unavailable (2x): could not push ci/check/train"),
        "{rows:?}"
    );

    let mut w = w;
    w.push_ok = true;
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["10".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Green];
    assert!(matches!(
        CiCheck::run(&w, "ccc3333"),
        CiOutcome::Green { .. }
    ));
    assert_eq!(w.unavailable_streak(), 0);
    assert_eq!(errors_now(&w), Vec::<serde_json::Value>::new());

    w.push_ok = false;
    *w.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        CiCheck::run(&w, "ddd4444"),
        CiOutcome::Unavailable(_)
    ));
    assert!(matches!(
        CiCheck::run(&w, "eee5555"),
        CiOutcome::Unavailable(_)
    ));
    assert_eq!(errors_now(&w).len(), 1);

    w.push_ok = true;
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Red {
        bad: vec!["x".into()],
        log: "/t/ci.log".into(),
    }];
    assert!(matches!(CiCheck::run(&w, "fff6666"), CiOutcome::Red { .. }));
    assert_eq!(w.unavailable_streak(), 0);
    assert_eq!(errors_now(&w), Vec::<serde_json::Value>::new());
}

#[test]
fn ci_check_pushes_to_train_branch_polls_records_checked_and_keeps_ref() {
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
        [("abcdef1234567".into(), TRAIN_BRANCH.into())]
    );
    assert_eq!(TRAIN_BRANCH, "ci/check/train");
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
    assert_eq!(
        red.pushed.borrow().as_slice(),
        [("1122334455".into(), TRAIN_BRANCH.into())]
    );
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

    let timeout = FakeCi::new(Some("tree2"));
    *timeout.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        CiCheck::run(&timeout, "deadbeef123"),
        CiOutcome::Unavailable(_)
    ));
    assert!(timeout.now.get() >= 1_000 + FIND_SECS);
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
    assert!(
        linux.contains("branches: [\"ci/check/**\"]") && !linux.contains("- main"),
        "linux-check.yml must trigger only on ci/check/**"
    );
    assert!(
        linux.contains(
            "key: ${{ runner.os }}-cargo-${{ env.RUST_VERSION }}-${{ hashFiles('Cargo.lock') }}-${{ github.run_id }}"
        ),
        "linux-check.yml must use rolling cargo cache key"
    );
    assert!(
        linux.contains(
            "${{ runner.os }}-cargo-${{ env.RUST_VERSION }}-${{ hashFiles('Cargo.lock') }}-"
        ),
        "linux-check.yml must restore from rolling cargo cache prefix"
    );
    assert!(
        linux.contains(
            "key: ${{ runner.os }}-board-cargo-${{ env.RUST_VERSION }}-${{ hashFiles('Cargo.lock', 'dev/board-window/Cargo.toml') }}-${{ github.run_id }}"
        ),
        "linux-check.yml must use rolling board cache key"
    );
    assert!(
        linux.contains("git diff --name-only origin/main...HEAD"),
        "linux-check.yml must gate jobs by changed files against origin/main"
    );
}

#[test]
fn real_ci_run_status_fails_fast_and_cancels_running_sibling_job() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen_srv = Arc::clone(&seen);
    let jobs_path = format!("GET /repos/{COPY}/actions/runs/42/jobs?per_page=100 ");
    let logs_path = format!("GET /repos/{COPY}/actions/jobs/9001/logs ");
    let cancel_path = format!("POST /repos/{COPY}/actions/runs/42/cancel ");
    let cancel_srv = cancel_path.clone();

    let server = thread::spawn(move || {
        for _ in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let first = req.lines().next().unwrap_or("").to_string();
            seen_srv.lock().unwrap().push(first.clone());
            let response = if first.starts_with(&jobs_path) {
                let body = r#"{"jobs":[{"id":9001,"status":"completed","conclusion":"failure","steps":[]},{"id":9002,"status":"in_progress","conclusion":null,"steps":[]}]}"#;
                format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
            } else if first.starts_with(&logs_path) {
                let body = "FAIL [ 0.01s] prw::a b::c\n";
                format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
            } else if first.starts_with(&cancel_srv) {
                "HTTP/1.1 202 Accepted\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}"
                    .to_string()
            } else {
                panic!("unexpected request: {first}");
            };
            stream.write_all(response.as_bytes()).unwrap();
        }
    });

    let tmp = std::env::temp_dir().join(format!("prw-ci-failfast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("dev")).unwrap();
    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    std::env::set_var("PR_WATCH_DEV_HOME", tmp.join("home"));

    let world = Real::at(&tmp.join("dev"), "");
    let status = RealCi::from(&world, "abcdef1234567").run_status("42");

    match status {
        CiRunStatus::Red { bad, .. } => assert_eq!(bad, vec!["prw::a b::c".to_string()]),
        other => panic!("expected Red, got {other:?}"),
    }
    server.join().unwrap();
    let reqs = seen.lock().unwrap().clone();
    assert!(
        reqs.iter().any(|r| r.starts_with(&cancel_path)),
        "expected cancel request, got {reqs:?}"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn real_ci_run_status_treats_skipped_gated_job_as_green() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let jobs_path = format!("GET /repos/{COPY}/actions/runs/77/jobs?per_page=100 ");

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let first = req.lines().next().unwrap_or("");
        assert!(first.starts_with(&jobs_path), "unexpected request: {first}");
        let body = r#"{"jobs":[{"id":1,"status":"completed","conclusion":"success"},{"id":2,"status":"completed","conclusion":"success"},{"id":3,"status":"completed","conclusion":"skipped"}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
    });

    let tmp = std::env::temp_dir().join(format!("prw-ci-skipped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("dev")).unwrap();
    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
    std::env::set_var("PR_WATCH_DEV_HOME", tmp.join("home"));

    let world = Real::at(&tmp.join("dev"), "");
    let status = RealCi::from(&world, "abcdef1234567").run_status("77");
    assert_eq!(status, CiRunStatus::Green);
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn ci_check_records_ci_child_span_under_ship() {
    let w = FakeCi::new(Some("tree123"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Green];
    let (out, lines) = crate::common::traced("ci-span", || {
        let ship = tracing::info_span!(target: "prw_test", "ship", item = "Ci item");
        ship.in_scope(|| CiCheck::run(&w, "abcdef1234567"))
    });
    assert_eq!(
        out,
        CiOutcome::Green {
            tree: "tree123".into()
        }
    );
    let [ci, ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!((ci.name.as_str(), ship.name.as_str()), ("ci", "ship"));
    assert_eq!(ci.parent.as_ref(), Some(&ship.id));
    assert_eq!(ci.fields["sha"], "abcdef1");
    assert_eq!(ci.fields["result"], "green");
    assert_eq!(ci.fields["item"], "Ci item");
}

#[test]
fn the_release_workflow_stays_off_until_the_repo_variable_says_on() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/release-dmg.yml");
    let text = std::fs::read_to_string(file).unwrap();
    let (_, jobs) = text.split_once("\njobs:\n").unwrap();
    let starts: Vec<usize> = jobs
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            line.len() > 2 && line.starts_with("  ") && !line[2..].starts_with([' ', '#'])
        })
        .map(|(at, _)| at)
        .collect();
    assert!(starts.len() >= 3, "{starts:?}");
    let lines: Vec<&str> = jobs.lines().collect();
    for at in starts {
        assert_eq!(
            lines[at + 1].trim(),
            "if: vars.RELEASE_BUILDS == 'on'",
            "the job{} runs on every tag",
            lines[at]
        );
    }
}

#[test]
fn release_workflow_builds_windows_and_linux_with_checksums() {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let release = std::fs::read_to_string(workflows.join("release-dmg.yml")).unwrap();
    let rust = std::fs::read_to_string(workflows.join("rust.yml")).unwrap();
    for expected in [
        "windows-latest",
        "ubuntu-latest",
        ".sha256",
        Cargo::RUST_VERSION,
        "--clobber",
        "PR-Watch-$TAG-windows-x86_64.zip",
        "PR-Watch-$TAG-linux-x86_64.tar.gz",
    ] {
        assert!(
            release.contains(expected),
            "release-dmg.yml misses {expected}"
        );
    }
    for expected in [
        "schedule:",
        "0 3 * * *",
        "-${{ github.run_id }}",
        "prw-window --features dev",
        "if: (runner.os == 'macOS' || runner.os == 'Linux') && !inputs.tests",
    ] {
        assert!(rust.contains(expected), "rust.yml misses {expected}");
    }
}

fn workflow(name: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(name);
    std::fs::read_to_string(file).unwrap()
}

fn run_blocks(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = vec![];
    for (at, line) in lines.iter().enumerate() {
        let Some(rest) = line.trim_start().strip_prefix("run:") else {
            continue;
        };
        let indent = line.len() - line.trim_start().len();
        let mut block = rest.to_string();
        for next in &lines[at + 1..] {
            let deeper = next.len() - next.trim_start().len() > indent;
            if !next.trim().is_empty() && !deeper {
                break;
            }
            block.push('\n');
            block.push_str(next);
        }
        blocks.push(block);
    }
    blocks
}

fn step(text: &str, name: &str) -> String {
    let start = text
        .find(&format!("      - name: {name}"))
        .unwrap_or_else(|| panic!("no step {name}"));
    let rest = &text[start + 8..];
    let end = rest.find("\n      - ").map_or(rest.len(), |n| n + 1);
    text[start..start + 8 + end].to_string()
}

#[test]
fn the_windows_tests_end_after_sixty_seconds_but_the_three_long_tests_keep_their_own_limit() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.config/nextest.toml"),
    )
    .unwrap();
    let windows = text
        .find("platform = 'cfg(windows)'")
        .expect("a Windows override");
    assert!(
        text[windows..]
            .lines()
            .take(3)
            .any(|l| l == "slow-timeout = { period = \"30s\", terminate-after = 2 }"),
        "{text}"
    );
    for long in [
        "a_control_the_window_has_presses_and_sends_what_its_line_names",
        "=docs::docs_pictures",
        "=profile::profiles_all_seventeen_screens_over_long_lists",
    ] {
        assert!(
            text.find(long).unwrap() < windows,
            "{long} comes after the Windows override"
        );
    }
    assert!(
        text.find("[[profile.default.overrides]]\nplatform")
            .is_some(),
        "the Windows override is its own block"
    );
}

#[test]
fn rust_yml_runs_one_system_and_the_chosen_tests_on_a_dispatch_and_all_of_it_otherwise() {
    let rust = workflow("rust.yml");
    let dispatch = rust.split("workflow_dispatch:").nth(1).unwrap();
    let inputs = dispatch.split("permissions:").next().unwrap();
    assert!(
        inputs.contains("inputs:")
            && inputs.contains("\n      system:")
            && inputs.contains("\n      tests:"),
        "{inputs}"
    );
    assert!(
        rust.contains("cron: \"0 3 * * *\"")
            && rust.contains("branches: [\"ci/**\", \"!ci/check/**\"]")
    );
    for block in run_blocks(&rust) {
        assert!(
            !block.contains("${{ inputs") && !block.contains("${{inputs"),
            "{block}"
        );
    }
    assert!(step(&rust, "Test").contains("TESTS: ${{ inputs.tests }}"));
    assert!(step(&rust, "Test").contains("-E \"$TESTS\""));
    let matrix = rust
        .split("matrix:")
        .nth(1)
        .unwrap()
        .split("defaults:")
        .next()
        .unwrap();
    for system in ["windows", "linux", "macos"] {
        assert_eq!(
            matrix.matches(&format!("\"name\":\"{system}\"")).count(),
            2,
            "{system}: its own row and the row of all three: {matrix}"
        );
        assert!(
            matrix.contains(&format!("inputs.system == '{system}'")),
            "{matrix}"
        );
    }
    assert!(matrix.trim_end().ends_with("}}"), "{matrix}");
    assert!(
        !rust.contains("if: ${{ matrix"),
        "a job-level if cannot read the matrix"
    );
    for name in ["Format", "Clippy", "Doctests"] {
        assert!(
            step(&rust, name).contains("if: ${{ !inputs.tests }}"),
            "{name}"
        );
    }
    assert!(step(&rust, "Dev window tests").contains("&& !inputs.tests"));
    for name in ["Stubs and git", "Rust", "Nextest", "Test"] {
        assert!(
            !step(&rust, name).contains("if: ${{ !inputs"),
            "{name} must run on every run"
        );
    }
}

#[test]
fn a_dispatch_with_chosen_tests_only_restores_the_cache() {
    let rust = workflow("rust.yml");
    assert_eq!(rust.matches("uses: actions/cache@v4").count(), 1);
    assert_eq!(rust.matches("uses: actions/cache/restore@v4").count(), 1);
    let saving = &rust[rust.find("uses: actions/cache@v4").unwrap()..];
    assert!(
        saving
            .lines()
            .take(3)
            .any(|l| l.trim() == "if: ${{ !inputs.tests }}"),
        "{saving}"
    );
    let restoring = &rust[rust.find("uses: actions/cache/restore@v4").unwrap()..];
    assert!(
        restoring
            .lines()
            .take(3)
            .any(|l| l.trim() == "if: ${{ inputs.tests }}"),
        "{restoring}"
    );
}

#[test]
fn the_test_timeout_the_failed_tests_line_says_is_the_workflow_s_limit() {
    let rust = workflow("rust.yml");
    assert!(
        rust.contains(&format!(
            "timeout-minutes: {}",
            prw_dev::cmds::brokentests::CUT_MINUTES
        )),
        "the line says `cut at N min` from brokentests::CUT_MINUTES"
    );
}
