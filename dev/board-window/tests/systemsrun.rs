use prw_dev::cmds::brokentests::Broken;
use prw_dev::cmds::systemsrun::{after_run, first_error, runs_of, watch_run, RunWorld, Step};
use serde_json::{json, Value};

const LOG: &str = "2026-11-07T18:43:01.1234567Z ##[group]Run cargo clippy\n\
2026-11-07T18:43:09.1234567Z error: method `options` is never used\n\
2026-11-07T18:43:09.1234567Z   --> crates/core/src/notify.rs:27:5\n\
2026-11-07T18:43:10.1234567Z ##[error]Process completed with exit code 101.";

struct Fake {
    looks: Vec<Value>,
    api: String,
    look: usize,
    calls: Vec<String>,
    clock: u64,
    log: String,
    runs: String,
    broke: Vec<(String, Broken)>,
}

fn fake(looks: Vec<Value>, api: &str) -> Fake {
    Fake {
        looks,
        api: api.to_string(),
        look: 0,
        calls: vec![],
        clock: 0,
        log: String::new(),
        runs: String::new(),
        broke: vec![],
    }
}

impl RunWorld for Fake {
    fn get(&mut self, _seconds: u64, path: &str) -> String {
        self.calls.push(format!("GET {path}"));
        if path.contains("/jobs?per_page=") {
            let jobs = &self.looks[self.look.min(self.looks.len() - 1)];
            self.look += 1;
            json!({ "jobs": jobs }).to_string()
        } else if path.contains("/runs?head_sha=") {
            self.runs.clone()
        } else if path.ends_with("/logs") {
            self.api.clone()
        } else {
            String::new()
        }
    }
    fn post(&mut self, _seconds: u64, path: &str) -> String {
        self.calls.push(format!("POST {path}"));
        String::new()
    }
    fn pause(&mut self, seconds: u64) {
        self.clock += seconds;
    }
    fn now(&mut self) -> u64 {
        self.clock
    }
    fn log(&mut self, text: &str) {
        self.log.push_str(text);
    }
    fn broke(&mut self, system: &str, broken: Broken) {
        self.broke.push((system.to_string(), broken));
    }
}

fn job(name: &str, status: &str, conclusion: &str, id: u64, failed_step: &str) -> Value {
    let steps = if failed_step.is_empty() {
        json!([])
    } else {
        json!([{ "name": failed_step, "conclusion": "failure" }])
    };
    json!({ "name": name, "status": status, "conclusion": conclusion, "id": id, "steps": steps })
}

fn done(linux: &str) -> Value {
    json!([
        job("windows", "completed", "success", 0, ""),
        job("linux", "completed", linux, 1, "Test"),
        job("macos", "completed", "success", 2, "")
    ])
}

#[test]
fn a_failed_job_s_log_is_saved_when_it_ends_and_the_cancel_comes_last() {
    let waits = job("windows", "queued", "", 9, "");
    let red = job("linux", "completed", "failure", 7, "Clippy");
    let mut w = fake(
        vec![
            json!([
                waits.clone(),
                job("linux", "in_progress", "", 7, ""),
                job("macos", "in_progress", "", 8, "")
            ]),
            json!([
                waits.clone(),
                red.clone(),
                job("macos", "in_progress", "", 8, "")
            ]),
            json!([waits, red, job("macos", "completed", "failure", 8, "Test")]),
        ],
        LOG,
    );
    let mut said: Vec<String> = vec![];
    let answer = watch_run(
        &mut w,
        "41",
        &mut |system, text| said.push(format!("{system}: {text}")),
        100,
        30,
    );
    let answer = after_run(&mut w, "41", answer);
    assert_eq!(
        (
            answer["windows"].as_str(),
            answer["linux"].as_str(),
            answer["macos"].as_str()
        ),
        ("", "failure", "failure")
    );
    assert_eq!(w.calls[2], "GET repos/st4s1k/pr-watch/actions/jobs/7/logs");
    assert_eq!(w.calls.iter().filter(|c| c.ends_with("/logs")).count(), 2);
    assert_eq!(
        said,
        [
            "linux: Clippy: method `options` is never used, crates/core/src/notify.rs:27",
            "macos: Test: method `options` is never used, crates/core/src/notify.rs:27"
        ]
    );
    assert_eq!(
        w.calls.last().unwrap(),
        "POST repos/st4s1k/pr-watch/actions/runs/41/cancel"
    );
    assert!(
        w.log.find("== linux ==").unwrap() < w.log.find("== macos ==").unwrap(),
        "{}",
        w.log
    );
    assert_eq!(w.log.matches("error: method").count(), 2);

    let mut green = fake(vec![done("success")], LOG);
    let answer = watch_run(
        &mut green,
        "41",
        &mut |_, _| panic!("nothing failed"),
        100,
        30,
    );
    let answer = after_run(&mut green, "41", answer);
    assert!(
        answer.values().all(|a| a == "success") && answer.len() == 3,
        "{answer:?}"
    );
    assert_eq!(
        green.calls,
        ["GET repos/st4s1k/pr-watch/actions/runs/41/jobs?per_page=100"]
    );
}

#[test]
fn first_error_names_the_step_the_error_and_its_file() {
    let steps = [
        Step {
            name: "Build".to_string(),
            conclusion: "success".to_string(),
        },
        Step {
            name: "Clippy".to_string(),
            conclusion: "failure".to_string(),
        },
    ];
    assert_eq!(
        first_error(&steps, LOG),
        "Clippy: method `options` is never used, crates/core/src/notify.rs:27"
    );
    assert_eq!(
        first_error(
            &steps,
            "2026-11-07T18:43:09.1Z error[E0308]: mismatched types\nno place"
        ),
        "Clippy: mismatched types"
    );
    assert_eq!(
        first_error(
            &[],
            "2026-11-07T18:43:10.1Z ##[error]Process completed with exit code 1."
        ),
        "Process completed with exit code 1."
    );
    assert_eq!(first_error(&steps, "nothing to see"), "Clippy");

    let mut said: Vec<String> = vec![];
    let mut no_error = fake(
        vec![done("failure")],
        "2026-11-07T18:43:10.1Z ##[error]Process completed with exit code 1.",
    );
    watch_run(
        &mut no_error,
        "41",
        &mut |_, text| said.push(text.to_string()),
        0,
        30,
    );
    assert_eq!(said, ["Test: Process completed with exit code 1."]);

    let mut said: Vec<String> = vec![];
    let mut no_log = fake(vec![done("failure")], "");
    let answer = watch_run(
        &mut no_log,
        "41",
        &mut |system, text| said.push(format!("{system}: {text}")),
        0,
        30,
    );
    assert_eq!(answer["macos"], "success");
    assert_eq!(said, ["linux: no log for linux"]);
}

const CUT_LOG: &str = "2026-12-17T06:43:18.1058534Z     Starting 10 tests across 3 binaries\n\
2026-12-17T06:43:19.1058534Z         PASS [   0.600s] (  1/10) prw-app::all a_test_that_passes\n\
2026-12-17T06:43:20.1058534Z         FAIL [   0.280s] (  2/10) prw-app::all a_test_that_fails\n\
2026-12-17T06:43:21.1058534Z   stderr ───\n\
2026-12-17T06:43:22.1058534Z     thread 'a_test_that_fails' panicked at crates/app/tests/all.rs:31:5:\n\
2026-12-17T06:43:23.1058534Z     missing sibling binary\n\
2026-12-17T06:43:24.1058534Z      TIMEOUT [ 180.019s] (  3/10) prw-chat members::a_test_that_hangs\n\
2026-12-17T06:43:25.1058534Z ##[error]The operation was canceled.\n";

const ONLY_PASSES: &str = "2026-12-17T06:43:18.1058534Z     Starting 10 tests across 3 binaries\n\
2026-12-17T06:43:19.1058534Z         PASS [   0.600s] (  1/10) prw-app::all a_test_that_passes\n";

fn windows_is(conclusion: &str) -> Value {
    json!([
        job("windows", "completed", conclusion, 5, "Test"),
        job("linux", "completed", "success", 6, ""),
        job("macos", "completed", "success", 7, "")
    ])
}

#[test]
fn a_cut_job_with_failed_or_hung_tests_in_its_log_is_a_failure_that_names_them() {
    for cut in ["cancelled", "timed_out", "failure"] {
        let mut w = fake(vec![windows_is(cut)], CUT_LOG);
        let mut said: Vec<String> = vec![];
        let answer = watch_run(
            &mut w,
            "41",
            &mut |system, text| said.push(format!("{system}: {text}")),
            0,
            30,
        );
        assert_eq!(answer["windows"], "failure", "{cut}");
        assert_eq!(answer["linux"], "success", "{cut}");
        assert!(said.is_empty(), "{cut}: {said:?}");
        assert_eq!(w.broke.len(), 1, "{cut}");
        assert_eq!(w.broke[0].0, "windows");
        assert_eq!(
            w.broke[0].1.names(),
            [
                "prw-app::all::a_test_that_fails",
                "prw-chat::members::a_test_that_hangs"
            ]
        );
        assert_eq!(
            w.broke[0].1.line(),
            "1 fail, 1 hang, 7 never ran (cut at 45 min)"
        );
        assert!(w.log.contains("== windows =="), "{}", w.log);
        assert!(w
            .calls
            .contains(&"GET repos/st4s1k/pr-watch/actions/jobs/5/logs".to_string()));
    }
}

#[test]
fn a_cut_job_with_no_log_or_only_passes_stays_no_answer_and_says_nothing() {
    for log in [
        "",
        ONLY_PASSES,
        "2026-12-17T06:43:25.1Z ##[error]The operation was canceled.",
    ] {
        for cut in ["cancelled", "timed_out"] {
            let mut w = fake(vec![windows_is(cut)], log);
            let answer = watch_run(
                &mut w,
                "41",
                &mut |system, text| panic!("{system}: {text}"),
                0,
                30,
            );
            assert_eq!(answer["windows"], cut);
            assert_eq!(w.broke, []);
        }
    }
}

#[test]
fn a_failure_with_no_failed_test_in_its_log_is_said_as_before() {
    let mut w = fake(vec![windows_is("failure")], LOG);
    let mut said: Vec<String> = vec![];
    let answer = watch_run(
        &mut w,
        "41",
        &mut |system, text| said.push(format!("{system}: {text}")),
        0,
        30,
    );
    assert_eq!(answer["windows"], "failure");
    assert_eq!(w.broke, []);
    assert_eq!(
        said,
        ["windows: Test: method `options` is never used, crates/core/src/notify.rs:27"]
    );
}

#[test]
fn a_run_of_a_linux_or_windows_test_branch_is_not_one_of_the_commit_s_runs() {
    let mut w = fake(vec![], "");
    w.runs = json!({ "workflow_runs": [
        { "id": 1, "head_branch": "ci/abc1234" },
        { "id": 2, "head_branch": "windows-test/tools-x-1a2b3c4d" },
        { "id": 5, "head_branch": "linux-test/tools-x-1a2b3c4d" },
        { "id": 3, "head_branch": "main" },
        { "id": 4 }
    ]})
    .to_string();
    assert_eq!(runs_of(&mut w, "abc"), ["1", "3", "4"]);
}

fn with_halves(one: (&str, &str), two: (&str, &str)) -> Value {
    json!([
        job("windows", "completed", "success", 0, ""),
        job("linux", "completed", "success", 1, ""),
        job("macos-1", one.0, one.1, 2, "Test"),
        job("macos-2", two.0, two.1, 3, "Clippy")
    ])
}

fn watched(w: &mut Fake, wait: u64) -> (std::collections::BTreeMap<String, String>, Vec<String>) {
    let mut said: Vec<String> = vec![];
    let answer = watch_run(
        w,
        "41",
        &mut |system, text| said.push(format!("{system}: {text}")),
        wait,
        30,
    );
    (answer, said)
}

#[test]
fn the_two_mac_halves_both_green_are_one_green_macos() {
    let mut w = fake(
        vec![with_halves(
            ("completed", "success"),
            ("completed", "success"),
        )],
        LOG,
    );
    let (answer, said) = watched(&mut w, 100);
    assert_eq!(answer["macos"], "success");
    assert_eq!(answer.len(), 3, "{answer:?}");
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn one_red_mac_half_is_a_red_macos_that_says_its_error_once() {
    let mut w = fake(
        vec![with_halves(
            ("completed", "success"),
            ("completed", "failure"),
        )],
        LOG,
    );
    let (answer, said) = watched(&mut w, 100);
    assert_eq!(answer["macos"], "failure");
    assert_eq!(
        said,
        ["macos: Clippy: method `options` is never used, crates/core/src/notify.rs:27"]
    );
}

#[test]
fn two_red_mac_halves_give_both_failures_to_macos() {
    let mut w = fake(
        vec![with_halves(
            ("completed", "failure"),
            ("completed", "failure"),
        )],
        CUT_LOG,
    );
    let (answer, _) = watched(&mut w, 100);
    assert_eq!(answer["macos"], "failure");
    let systems: Vec<&str> = w.broke.iter().map(|(system, _)| system.as_str()).collect();
    assert_eq!(systems, ["macos", "macos"]);
}

#[test]
fn a_cancelled_mac_half_leaves_macos_without_an_answer_from_the_green_one() {
    let mut w = fake(
        vec![with_halves(
            ("completed", "success"),
            ("completed", "cancelled"),
        )],
        LOG,
    );
    let (answer, said) = watched(&mut w, 100);
    assert_eq!(answer["macos"], "cancelled");
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn macos_waits_while_one_mac_half_still_runs() {
    let mut w = fake(
        vec![
            with_halves(("completed", "success"), ("in_progress", "")),
            with_halves(("completed", "success"), ("completed", "success")),
        ],
        LOG,
    );
    let (answer, _) = watched(&mut w, 100);
    assert_eq!(answer["macos"], "success");
    assert_eq!(w.look, 2);

    let mut late = fake(
        vec![with_halves(("completed", "success"), ("in_progress", ""))],
        LOG,
    );
    let (answer, _) = watched(&mut late, 0);
    assert_eq!(answer["macos"], "");
}
