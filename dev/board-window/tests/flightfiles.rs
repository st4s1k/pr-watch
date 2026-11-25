// The In flight read from real processes and session files: a suite found by the folder it works in (lsof), an item checked by its
// own full suite or a rerun of its failed tests, and a runner session's newest step in its <answer>.live, which keeps a quiet build
// from looking stuck. The processes are real `sleep`s in the temp world, killed when the test ends; nothing outside it is touched.
mod common;
use common::{commit_files, item_of, tag_head, Lanes, LOOPS};
use prw_dev::reader::models::ModelRow;
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_dev::reader::sessions::{self, Dirs};
use prw_dev::reader::shipping::StageState::Running;
use prw_dev::reader::stages::StageName;
use prw_dev::reader::Kept;
use serde_json::json;

const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\n**Fixed** a thing.\n\n## v1.2.3\n";

fn the_item(w: &Lanes, changelog: &str) -> String {
    let sha = commit_files(
        &w.t,
        "The item. More words",
        &[("a.txt", "x"), ("CHANGELOG.md", changelog)],
    );
    tag_head(&w.t, "v1.2.3");
    w.t.item(
        "app",
        "the-item",
        json!({"title": "The item.", "size": "M", "kind": "bug"}),
    );
    sha
}

fn words(
    s: &prw_dev::reader::stages::Stage,
) -> (prw_dev::reader::shipping::StageState, &str, &str, &str) {
    (
        s.state,
        s.value.as_str(),
        s.unit.as_str(),
        s.detail.as_str(),
    )
}

fn stage(f: &prw_dev::reader::flight::Flight, name: StageName) -> prw_dev::reader::stages::Stage {
    f.stages.iter().find(|s| s.name == name).unwrap().clone()
}

/// A real process that works in `dir` for a while (so lsof can say where), as ps would show it with `command`; killed by `Drop`
struct Suite(std::process::Child, Proc);

impl Suite {
    fn start(dir: &std::path::Path, command: &str, secs: u64) -> Suite {
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::write(dir.join("tests/run.sh"), "exec sleep 60\n").unwrap();
        let child = std::process::Command::new("bash")
            .arg("tests/run.sh")
            .current_dir(dir)
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300)); // it has started, and `exec`ed
        let proc = Proc {
            pid: child.id().to_string(),
            ppid: "1".into(),
            secs,
            command: command.into(),
        };
        Suite(child, proc)
    }
}

impl Drop for Suite {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_suite_is_found_by_the_folder_it_works_in() {
    let w = Lanes::new("suites", LOOPS);
    let (mine, other) = (
        Suite::start(&w.test, "/bin/bash tests/run.sh", 90),
        Suite::start(&w.t.path().join("elsewhere"), "/bin/bash tests/run.sh", 90),
    );
    let launchd = Proc {
        pid: "1".into(),
        ppid: "0".into(),
        secs: 5,
        command: "/sbin/launchd".into(),
    };
    let table = vec![mine.1.clone(), other.1.clone(), launchd.clone()];
    let found = prw_dev::reader::procs::suites_in(&table, &w.test).unwrap();
    assert_eq!(
        found,
        std::slice::from_ref(&mine.1),
        "the one that works in the test checkout, not the build session's own run elsewhere"
    );
    assert_eq!(
        prw_dev::reader::procs::suites_in(&[launchd], &w.test).unwrap(),
        [],
        "none run: no lsof call"
    );
}

#[test]
fn an_item_checked_by_its_own_full_suite_or_a_rerun_shows_that_in_its_check() {
    let mut w = Lanes::new("ownsuite", LOOPS);
    // the test checkout is a git repo of its own, with the commit the suite runs
    std::fs::create_dir_all(&w.test).unwrap();
    let git = |args: &[&str]| common::git(&w.test, &common::ago(0), args);
    git(&["init", "-q"]);
    std::fs::write(w.test.join("a.txt"), "x").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "The tested item. More words"]);
    let sha = git(&["rev-parse", "--short", "HEAD"]);
    let log = [
        "10:00 start: The tested item.",
        "10:10   the last suite: Ran 100 tests in 120.0s",
    ];
    // its full suite: running 60 s of an expected 3.5 min, ending at 10:32
    let suite = Suite::start(&w.test, "/bin/bash tests/run.sh", 60);
    w.table = ps_lines(LOOPS);
    w.table.push(suite.1.clone());
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(f.commit, sha);
    assert_eq!(
        words(&stage(&f, StageName::Check)),
        (Running, "1", "of ~4 min", "the full suite · ends 10:32")
    );
    drop(suite);
    // a rerun of the failed tests alone, while the item's ship checks
    let item = the_item(&w, CHANGELOG);
    let rerun = Suite::start(&w.test, "/bin/bash tests/run.sh test_a.B.c test_a.B.d", 125);
    w.table = ps_lines(&format!(
        "{LOOPS}  210   200     0:10 /x/board-window/target/release/prw-dev run ship {item}\n"
    ));
    w.table.push(rerun.1.clone());
    let parsed = format!("10:29   {} parses", &item[..7]);
    let f = item_of(&w.flights(&[parsed.as_str()]), "queue");
    assert_eq!(
        words(&stage(&f, StageName::Check)),
        (Running, "2", "min", "rerunning 2 tests alone")
    );
}

/// The feature runner's build session of 5 h 30 min as ps shows it (live beside claude, under one shell), its answer file in
/// sessions/ with its pid and, when given, a .live file with these lines: the sessions as the reader makes them, and the table
fn quiet_build(w: &Lanes, live: Option<&str>) -> (prw_dev::reader::sessions::Sessions, Vec<Proc>) {
    let name = "20261030-050000-build.txt";
    let answer = w.t.path().join("sessions").join(name);
    w.t.file(&format!("sessions/{name}.pid"), "103\n");
    let _ = std::fs::remove_file(format!("{}.live", answer.display()));
    if let Some(lines) = live {
        w.t.file(&format!("sessions/{name}.live"), lines);
    }
    let table = ps_lines(&format!(
        "{LOOPS}  101   200  5:30:00 bash\n  102   101  5:30:00 /t/board-window/target/release/prw-dev run live {} build\n  103   101  5:30:00 claude -p go\n",
        answer.display()
    ));
    let models = [ModelRow {
        alias: "sonnet".into(),
        version: "Sonnet 5.5".into(),
        line: String::new(),
    }];
    let dirs = Dirs::of(w.t.path(), &w.t.path().parent().unwrap().join("claude"));
    (
        sessions::read(
            &mut Kept::default(),
            &dirs,
            &Ok(table.clone()),
            &models,
            w.now,
        ),
        table,
    )
}

#[test]
fn a_steps_time_in_the_session_file_keeps_a_quiet_build_from_looking_stuck() {
    let mut w = Lanes::new("livesteps", LOOPS);
    the_item(&w, CHANGELOG);
    let log = ["05:00 start: The item."];
    let build = |w: &mut Lanes, live: Option<&str>| {
        (w.sessions, w.table) = quiet_build(w, live);
        let step = w.sessions.runner.first().map(|s| s.step.clone());
        (
            stage(&item_of(&w.flights(&log), "queue"), StageName::Build),
            step,
        )
    };
    // its newest step is 5 min old: alive, though its lane wrote nothing for 5 h 30 min
    let (alive, step) = build(
        &mut w,
        Some("05:00 run    start\n10:25 edit   board-window/src/lib.rs\n"),
    );
    assert_eq!(
        (alive.state, alive.stuck, step.as_deref()),
        (Running, false, Some("10:25")),
        "the newest line that starts with a time"
    );
    // its newest step is from 05:01: no step since, stuck
    let (quiet, step) = build(
        &mut w,
        Some("05:00 run    start\n05:01 edit   board-window/src/lib.rs\nnot a step\n"),
    );
    assert_eq!(
        (quiet.stuck, quiet.value.as_str(), step.as_deref()),
        (true, "stuck", Some("05:01"))
    );
    // a line with a time that is no time ("75:10") is no sign of life, and the read does not stop
    let (odd, step) = build(
        &mut w,
        Some("05:01 edit   board-window/src/lib.rs\n75:10 junk\n"),
    );
    assert_eq!((odd.stuck, step.as_deref()), (true, Some("75:10")));
    // no .live file at all: no step, and the build is judged by its lane's lines alone
    let (none, step) = build(&mut w, None);
    assert_eq!((none.stuck, step.as_deref()), (true, Some("")));
}

#[test]
fn the_suite_the_job_runs_shows_what_it_failed_so_far_and_its_rerun_what_it_runs_again() {
    let w = Lanes::new("livejob", LOOPS);
    std::fs::create_dir_all(&w.test).unwrap();
    let git = |args: &[&str]| common::git(&w.test, &common::ago(0), args);
    git(&["init", "-q"]);
    std::fs::write(w.test.join("a.txt"), "x").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "The tested item"]);
    let sha = git(&["rev-parse", "--short", "HEAD"]);
    let root = format!("{}/", w.test.display());
    let d = "-".repeat(70);
    let log = format!(
        "{d}\nFAIL: test_x (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 12, in test_x\nAssertionError: 1 != 2\n\n{d}\nERROR: test_y (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 20, in test_y\nKeyError: 'k'\n"
    );
    std::fs::create_dir_all(w.t.path().join("sessions")).unwrap();
    std::fs::write(
        w.t.path().join("sessions").join(format!("suite-{sha}.log")),
        log,
    )
    .unwrap();
    let job = Proc {
        pid: "400".into(),
        ppid: "1".into(),
        secs: 600,
        command: "/x/board-window/target/release/prw-dev run tests".into(),
    };
    let under = |s: &Suite| Proc {
        ppid: "400".into(),
        ..s.1.clone()
    };
    let full = Suite::start(&w.test, "/bin/bash tests/run.sh", 300);
    let started =
        ["2026-10-30 09:00 tests v1.2.3: the full suite, the night's run, beside the builds"];
    let lines = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tools = w.t.path();
    // its full run goes on: the tests it has failed so far
    let got = prw_dev::reader::testsjob::live(
        tools,
        &w.test,
        &[job.clone(), under(&full)],
        &lines(&started),
    )
    .unwrap();
    assert_eq!(got, (2, None));
    // an item's own suite is none of the job's
    assert_eq!(
        prw_dev::reader::testsjob::live(
            tools,
            &w.test,
            &[job.clone(), full.1.clone()],
            &lines(&started)
        )
        .unwrap(),
        (0, None)
    );
    // its suite line said failed - rerunning: the failed tests run again
    let rerun = Suite::start(
        &w.test,
        "/bin/bash tests/run.sh test_app.Built.test_x test_app.Built.test_y",
        30,
    );
    let mut said = lines(&started);
    said.push(
        "2026-10-30 09:30   suite abc1234 (30 min): failed test_app.Built - rerunning 2 alone"
            .into(),
    );
    assert_eq!(
        prw_dev::reader::testsjob::live(tools, &w.test, &[job.clone(), under(&rerun)], &said)
            .unwrap(),
        (0, Some(2))
    );
    assert_eq!(
        prw_dev::reader::testsjob::live(tools, &w.test, &[job], &said).unwrap(),
        (0, None),
        "no suite runs: none"
    );
}
