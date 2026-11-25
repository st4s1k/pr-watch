// What the three systems' check does while a run goes (src/cmds/systemsrun.rs, watch_run and after_run), through a made-up gh:
// a failed job's log is saved the moment its job ends, while another system's job still runs, and queue.log names its first
// error. No test pushes or runs gh. They were runner/ts/tests/systemsworld.test.mjs.
use prw_dev::cmds::systemsrun::{after_run, first_error, watch_run, RunWorld, Step};
use serde_json::{json, Value};

const LOG: &str = "2026-11-07T18:43:01.1234567Z ##[group]Run cargo clippy\n\
2026-11-07T18:43:09.1234567Z error: method `options` is never used\n\
2026-11-07T18:43:09.1234567Z   --> crates/core/src/notify.rs:27:5\n\
2026-11-07T18:43:10.1234567Z ##[error]Process completed with exit code 101.";

/// A made-up gh: look n shows looks[n] (the last one stays), a job's log is `api`; every call it got is kept, and only a pause
/// moves its clock
struct Fake {
    looks: Vec<Value>,
    api: String,
    look: usize,
    calls: Vec<String>,
    clock: u64,
    log: String,
}

fn fake(looks: Vec<Value>, api: &str) -> Fake {
    Fake {
        looks,
        api: api.to_string(),
        look: 0,
        calls: vec![],
        clock: 0,
        log: String::new(),
    }
}

impl RunWorld for Fake {
    fn gh(&mut self, _seconds: u64, args: &[&str]) -> String {
        self.calls.push(args.join(" "));
        match (args[0], args[1]) {
            ("run", "view") => {
                let jobs = &self.looks[self.look.min(self.looks.len() - 1)];
                self.look += 1;
                json!({ "jobs": jobs }).to_string()
            }
            ("api", _) => self.api.clone(),
            _ => String::new(),
        }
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
}

fn job(name: &str, status: &str, conclusion: &str, id: u64, failed_step: &str) -> Value {
    let steps = if failed_step.is_empty() {
        json!([])
    } else {
        json!([{ "name": failed_step, "conclusion": "failure" }])
    };
    json!({ "name": name, "status": status, "conclusion": conclusion, "databaseId": id, "steps": steps })
}

/// The three systems' jobs, all done, with that conclusion for linux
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
    assert_eq!(
        w.calls[2],
        "api repos/st4s1k/pr-watch/actions/jobs/7/logs --allow-escape-sequences"
    ); // linux, on the second look, before macos ends
    assert_eq!(w.calls.iter().filter(|c| c.starts_with("api")).count(), 2); // each failed job once
    assert_eq!(
        said,
        [
            "linux: Clippy: method `options` is never used, crates/core/src/notify.rs:27",
            "macos: Test: method `options` is never used, crates/core/src/notify.rs:27"
        ]
    );
    assert_eq!(
        w.calls.last().unwrap(),
        "run cancel 41 --repo st4s1k/pr-watch"
    ); // windows never answered
    assert!(
        w.log.find("== linux ==").unwrap() < w.log.find("== macos ==").unwrap(),
        "{}",
        w.log
    );
    assert_eq!(w.log.matches("error: method").count(), 2);

    let mut green = fake(vec![done("success")], LOG); // three green jobs read no log and cancel nothing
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
        ["run view 41 --repo st4s1k/pr-watch --json jobs"]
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
    ); // the column is dropped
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
    assert_eq!(said, ["Test: Process completed with exit code 1."]); // no error line: the ##[error] line

    let mut said: Vec<String> = vec![];
    let mut no_log = fake(vec![done("failure")], ""); // a log that cannot be read is a word, and the check goes on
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
