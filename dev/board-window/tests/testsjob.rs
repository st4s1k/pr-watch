// The tests job and a release's suite log, read by the window from real files in a temp tools folder: state/tests-job.json, the
// job's lines in queue.log, a made-up ps, and sessions/suite-<sha7>.log of a tag's commit in a temp git repo. No node: Log reads
// the lines itself and runs no command. A tests-job.json that is no JSON, or a log that is gone, is a reason in red.
mod common;
use common::saved;
use common::{commit_files, drawn_from, settle, tag_head, texts_and_dots, Tools, WIDE};
use egui_kittest::kittest::Queryable;
use jiff::Timestamp;
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_dev::reader::suitelog;
use prw_dev::reader::testsjob::{self, FailedTest, JobState, Outcome, Queued, TestsJob};
use prw_dev::reader::{Kept, Moment};
use prw_dev::Error;
use prw_dev::{Board, Recorder};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

const JOB: &str = "  400     1    10:00 /x/board-window/target/release/prw-dev run tests\n";

/// The job from the file `state` (none: no file), the log lines (the times are minutes of 2026-10-30) and these processes
fn job(t: &Tools, state: Option<&str>, log: &[&str], ps: &str) -> Result<TestsJob, String> {
    match state {
        Some(text) => t.file("state/tests-job.json", text),
        None => {
            let _ = std::fs::remove_file(t.path().join("state/tests-job.json"));
        }
    }
    let lines: Vec<String> = log.iter().map(|l| format!("2026-10-30 {l}")).collect();
    let table: Result<Vec<Proc>, Error> = Ok(ps_lines(ps));
    testsjob::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &lines,
        &table,
    )
    .map_err(|why| why.to_string())
}

fn test(name: &str, error: &str, queued: Queued) -> FailedTest {
    FailedTest {
        test: name.into(),
        error: error.into(),
        queued,
    }
}

#[test]
fn a_failed_run_lists_its_failing_tests_with_the_queued_and_the_already_queued() {
    let t = Tools::new("failedrun");
    let log = [
        "09:00 tests v1.2.3: the changed files' tests (3 files since v1.2.2), beside the builds",
        "09:05   changed tests abc1234 (2 min): failed test_a - rerunning 2, 4 at a time · Ran 5 tests",
        "09:05     FAIL test_a.A.test_x: boom",
        "09:05     FAIL test_a.A.test_y: bang",
        "09:06   rerun failed too",
        "09:07   tests v1.2.3: test_a.A.test_x: place 1 of 1: queued as an S · bug item",
        "09:07   tests v1.2.3: test_a.A.test_y already queued",
    ];
    let got = job(&t, None, &log, JOB).unwrap();
    assert_eq!(
        (got.state, got.tag.as_str(), got.result),
        (JobState::Failed, "v1.2.3", Some(Outcome::Failed))
    );
    assert_eq!(
        got.failed,
        [
            test("test_a.A.test_x", "boom", Queued::Yes),
            test("test_a.A.test_y", "bang", Queued::Already)
        ]
    );
    assert_eq!(
        (got.failed.len(), got.queued()),
        (2, 1),
        "2 failing, 1 queued"
    );
    // the file names them too: the file's names come first, each once; its queued list wins over the log's
    let file = json!({"state": "failed", "tag": "v1.2.3", "failed": ["test_a.A.test_z", "test_a.A.test_y"], "queued": ["test_a.A.test_y"], "sonar": "0 new queued, 31 maintainability"});
    let got = job(&t, Some(&file.to_string()), &log, JOB).unwrap();
    let names: Vec<_> = got
        .failed
        .iter()
        .map(|f| (f.test.as_str(), f.queued))
        .collect();
    assert_eq!(
        names,
        [
            ("test_a.A.test_z", Queued::No),
            ("test_a.A.test_y", Queued::Yes),
            ("test_a.A.test_x", Queued::No)
        ]
    );
    assert_eq!(got.sonar, "0 new queued, 31 maintainability");
}

#[test]
fn a_passed_run_shows_its_tag_and_no_failing_tests() {
    let t = Tools::new("passedrun");
    let log = [
        "09:00 tests v1.2.3: the full suite, the night's run, beside the builds",
        "09:30   suite abc1234: ALL CHECKS PASSED (Ran 900 tests in 1.0s) · 30 min",
        "09:31 tests v1.2.3: passed",
    ];
    let got = job(&t, None, &log, JOB).unwrap();
    assert_eq!(
        (
            got.state,
            got.tag.as_str(),
            got.result,
            got.failed.len(),
            got.sonar.as_str()
        ),
        (JobState::Passed, "v1.2.3", Some(Outcome::Passed), 0, "")
    );
    // idle with nothing done yet: no tag to show; the file's lastDone gives the result once it ended
    let got = job(&t, Some(r#"{"state": "idle", "tag": "v1.2.4"}"#), &[], JOB).unwrap();
    assert_eq!(
        (got.state, got.tag.as_str(), got.result),
        (JobState::Idle, "", None)
    );
    let got = job(&t, Some(r#"{"state": "idle", "tag": "v1.2.4", "lastDone": {"tag": "v1.2.3", "state": "passed", "at": "2026-10-30T09:31:00"}}"#), &[], JOB).unwrap();
    assert_eq!(
        (got.state, got.tag.as_str(), got.result),
        (JobState::Idle, "v1.2.4", Some(Outcome::Passed))
    );
}

#[test]
fn a_job_whose_process_does_not_run_is_off_and_one_that_runs_says_so() {
    let t = Tools::new("off");
    let file = r#"{"state": "running", "tag": "v1.2.3", "since": "2026-10-30T09:00:00"}"#;
    assert_eq!(
        job(&t, Some(file), &[], JOB).unwrap().state,
        JobState::Running
    );
    let program = "  400     1    10:00 /x/board-window/target/release/prw-dev run tests\n"; // tmux starts the program itself
    assert_eq!(
        job(&t, Some(file), &[], program).unwrap().state,
        JobState::Running
    );
    let off = job(&t, Some(file), &[], "  1 0 5 /sbin/launchd\n").unwrap();
    assert_eq!(
        (off.state, off.result, off.failed.len()),
        (JobState::Off, None, 0),
        "no process: off, whatever the file says"
    );
    let paused = job(
        &t,
        Some(r#"{"state": "paused", "tag": "v1.2.3"}"#),
        &[],
        JOB,
    )
    .unwrap();
    assert_eq!(paused.state, JobState::Paused);
}

#[test]
fn a_file_that_is_no_json_or_a_state_with_no_word_is_red_and_counted() {
    let t = Tools::new("badjob");
    for (text, why) in [
        ("{ not json", "state/tests-job.json is not JSON"),
        ("[1]", "state/tests-job.json is not a record"),
        (
            r#"{"state": "dancing"}"#,
            "state \"dancing\" is not running, idle, passed, failed, paused or off",
        ),
    ] {
        let err = job(&t, Some(text), &[], JOB).unwrap_err();
        assert!(err.contains(why), "{text}: {err}");
    }
    // a ps that cannot run is every part's reason
    let table: Result<Vec<Proc>, Error> = Err(Error::Failed("ps: exit 1".into()));
    assert_eq!(
        testsjob::read(&mut Kept::default(), &t.path().join("state"), &[], &table)
            .unwrap_err()
            .to_string(),
        "ps: exit 1"
    );
    // the overlay counts it for the header and draws the reason in the card
    t.file("state/tests-job.json", "{ not json");
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let unread = made["unread"].as_array().unwrap();
    assert!(
        unread.iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("Tests job: state/tests-job.json is not JSON")),
        "{unread:?}"
    );
    let mut r = saved();
    r["tests_job"] = made["tests_job"].clone();
    let h = drawn_from(Board::new(r), WIDE);
    let (texts, _) = texts_and_dots(&h);
    let red = texts
        .iter()
        .find(|x| x.words.starts_with("state/tests-job.json is not JSON"))
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_dev::theme::RED);
}

#[test]
fn the_card_says_the_tag_the_failing_and_queued_counts_and_the_sonar_note() {
    let mut r = saved();
    common::tests_job(&mut r, |j| {
        j.failed = vec![
            test("a.B.test_x", "e", Queued::Yes),
            test("a.B.test_y", "e", Queued::Already),
        ];
        j.sonar = "3 new queued, 412 maintainability".into();
    });
    let h = drawn_from(Board::new(r.clone()), WIDE);
    let (texts, _) = texts_and_dots(&h);
    let said = |w: &str| texts.iter().any(|t| t.words == w);
    assert!(
        said("v1.106.2")
            && said("2 failing, 1 queued")
            && said("3 new queued, 412 maintainability")
    );
    common::tests_job(&mut r, |j| {
        (j.result, j.failed, j.sonar) = (Some(Outcome::Passed), vec![], String::new())
    });
    let (texts, _) = texts_and_dots(&drawn_from(Board::new(r), WIDE));
    assert!(
        texts.iter().any(|t| t.words == "0 failing")
            && !texts.iter().any(|t| t.words == "SonarQube")
    );
}

// ---- the suite log

/// A temp tools folder in a repo whose one commit carries the tag; its session folder gets the log (and the rerun) for it
fn logged(name: &str, log: &str, rerun: Option<&str>) -> (Tools, String) {
    let t = Tools::new(name);
    let sha = commit_files(&t, "The release", &[("a.txt", "x")]);
    tag_head(&t, "v1.2.3");
    t.file(&format!("sessions/suite-{}.log", &sha[..7]), log);
    if let Some(r) = rerun {
        t.file(&format!("sessions/suite-{}.log.rerun", &sha[..7]), r);
    }
    (t, sha)
}

/// The log of a unittest run with two failed tests (the test checkout's path in the frames) and a failed check of tests/run.sh
fn suite(root: &str) -> String {
    format!(
        "== tests\n{b}\nFAIL: test_x (tests.test_app.Built)\nA docstring line.\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 12, in test_x\n    self.assertEqual(1, 2)\nAssertionError: 1 != 2\n\n{b}\nERROR: test_y (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 20, in test_y\n    boom()\nKeyError: 'k'\n\n{d}\nRan 5 tests in 1.0s\n\nFAILED (failures=1, errors=1)\n== docs\nFAIL the docs check\ndev/a.md:12: bad words\n",
        b = "=".repeat(70),
        d = "-".repeat(70),
    )
}

fn root(t: &Tools) -> String {
    format!(
        "{}/",
        prw_dev::reader::sessions::work_of(t.path())
            .join("test")
            .display()
    )
}

#[test]
fn a_suite_log_lists_what_failed_first_with_the_last_frame_and_the_errors_first_lines() {
    let (t, _) = logged("suite", "", None);
    let root = root(&t);
    let (t, sha) = logged("suite2", &suite(&root), None);
    let got = suitelog::read(t.path(), "v1.2.3").unwrap();
    let names: Vec<_> = got.failed.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "test_app.Built.test_x",
            "test_app.Built.test_y",
            "check.docs"
        ],
        "the tests, then the check, in the log's order"
    );
    let x = &got.failed[0].lines;
    assert_eq!(
        x[..],
        [
            "  File \"tests/test_app.py\", line 12, in test_x",
            "    self.assertEqual(1, 2)",
            "AssertionError: 1 != 2"
        ],
        "the test checkout's path is cut"
    );
    assert_eq!(got.failed[2].lines, ["the docs check", "dev/a.md:12"]);
    assert_eq!(
        (got.tag.as_str(), got.cut, got.log.len()),
        ("v1.2.3", 0, suite(&root).lines().count()),
        "{sha}"
    );
}

#[test]
fn a_rerun_that_failed_too_wins_over_the_full_run() {
    let (t, _) = logged("rerun0", "", None);
    let root = root(&t);
    let rerun = format!("{d}\nFAIL: test_x (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 12, in test_x\nAssertionError: still 1 != 2\n\n{d}\nRan 1 test in 0.1s\n\nFAILED (failures=1)\n", d = "-".repeat(70));
    let (t, _) = logged("rerun", &suite(&root), Some(&rerun));
    let got = suitelog::read(t.path(), "v1.2.3").unwrap();
    let names: Vec<_> = got.failed.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["test_app.Built.test_x"],
        "the rerun's failures only"
    );
    assert!(got.failed[0]
        .lines
        .iter()
        .any(|l| l.contains("still 1 != 2")));
    assert!(
        got.log
            .iter()
            .any(|l| l.starts_with("── the rerun of the failed tests")),
        "the whole log has the rerun after the full run"
    );
    // a rerun that passed all of them does not replace the full run's failures
    let (t, _) = logged(
        "rerunpassed",
        &suite(&root),
        Some("Ran 2 tests in 0.2s\n\nALL CHECKS PASSED\n"),
    );
    assert_eq!(suitelog::read(t.path(), "v1.2.3").unwrap().failed.len(), 3);
}

#[test]
fn a_log_of_5000_lines_shows_the_last_4000_and_counts_the_cut_ones() {
    let lines: Vec<String> = (1..=5000).map(|n| format!("line {n}")).collect();
    let (t, _) = logged("long", &lines.join("\n"), None);
    let got = suitelog::read(t.path(), "v1.2.3").unwrap();
    assert_eq!(
        (
            got.log.len(),
            got.cut,
            got.log[0].as_str(),
            got.log[3999].as_str()
        ),
        (4000, 1000, "line 1001", "line 5000")
    );
}

#[test]
fn a_tag_with_no_log_or_no_commit_says_why() {
    let t = Tools::new("nolog");
    let sha = commit_files(&t, "The release", &[("a.txt", "x")]);
    tag_head(&t, "v1.2.3");
    assert_eq!(
        suitelog::read(t.path(), "v1.2.3").unwrap_err().to_string(),
        format!(
            "No suite log for v1.2.3: sessions/suite-{}.log is gone.",
            &sha[..7]
        )
    );
    let why = suitelog::read(t.path(), "v9.9.9").unwrap_err().to_string();
    assert!(why.contains("git rev-list of v9.9.9 failed"), "{why}");
}

#[test]
fn log_opens_the_lines_under_the_card_and_runs_no_command() {
    let (t, _) = logged("logcard", "", None);
    let root = root(&t);
    let (t, _) = logged("logcard2", &suite(&root), None);
    let mut r = saved();
    common::tests_job(&mut r, |j| j.tag = "v1.2.3".into());
    let rec = Recorder::new();
    let mut board = Board::running(r, Arc::new(rec.clone()));
    board.tools = Some(t.path().to_path_buf());
    let mut h = drawn_from(board, WIDE);
    common::click_in(&mut h, "TESTS", "Log");
    let end = Instant::now() + Duration::from_secs(3);
    while h.state().suite.is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
        settle(&mut h);
    }
    settle(&mut h);
    assert!(rec.calls().is_empty(), "no command ran: {:?}", rec.calls());
    h.get_by_label("test_app.Built.test_x");
    assert_eq!(
        h.get_all_by_label("AssertionError: 1 != 2").count(),
        2,
        "under its failure, and again in the whole log"
    );
    h.get_by_label("check.docs");
    // a log that is gone shows its reason in red and the header counts it
    let mut board = Board::new(saved());
    board.tools = Some(t.path().to_path_buf());
    board.suite = None;
    let mut h = drawn_from(board, WIDE);
    h.state_mut().read_suite("v9.9.9");
    let end = Instant::now() + Duration::from_secs(3);
    while h.state().suite.is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
        settle(&mut h);
    }
    settle(&mut h);
    let lines = h.state().unread();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("Suite log: git rev-list of v9.9.9 failed")),
        "{lines:?}"
    );
}

/// The same read as of a made-up moment (2026-10-07 10:50) with `latest` the newest release
fn job_at(t: &Tools, file: serde_json::Value, latest: &str) -> TestsJob {
    t.file("state/tests-job.json", &file.to_string());
    let table: Result<Vec<Proc>, Error> = Ok(ps_lines(JOB));
    let now = jiff::civil::date(2026, 10, 7)
        .at(10, 50, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp();
    let around = testsjob::Around {
        now,
        latest,
        failing_now: 0,
        rerunning: None,
    };
    testsjob::read_at(
        &mut Kept::default(),
        &t.path().join("state/tests-job.json"),
        &[],
        &table,
        &around,
    )
    .unwrap()
}

#[test]
fn what_the_runner_writes_for_a_failed_run_is_read_back_with_its_minutes_and_when() {
    let t = Tools::new("readback");
    let file = json!({"state": "idle", "at": "2026-10-07T10:45:00", "tag": "v1.0.1", "failed": ["a.A.test_one"], "queued": ["a.A.test_one"], "minutes": 41,
        "lastDone": {"tag": "v1.0.1", "state": "failed", "at": "2026-10-07T10:41:00"}});
    let got = job_at(&t, file, "v1.0.1");
    assert_eq!(
        (
            got.state,
            got.tag.as_str(),
            got.result,
            got.minutes,
            got.at.as_str()
        ),
        (
            JobState::Idle,
            "v1.0.1",
            Some(Outcome::Failed),
            Some(41),
            "10:41"
        )
    );
    assert_eq!(got.failed, [test("a.A.test_one", "", Queued::Yes)]);
    assert_eq!(got.next, "", "no newer release");
}

#[test]
fn an_idle_job_after_a_cut_suite_names_the_last_one_that_ended_and_the_newer_release_is_next() {
    let t = Tools::new("cutsuite");
    let file = json!({"state": "idle", "at": "2026-10-07T05:21:00", "tag": "v1.125.1", "lastDone": {"tag": "v1.125.1", "state": "passed", "at": "2026-10-07T04:38:00"}});
    let got = job_at(&t, file, "v1.126.0");
    assert_eq!(
        (got.tag.as_str(), got.result, got.next.as_str()),
        ("v1.125.1", Some(Outcome::Passed), "v1.126.0")
    );
}

#[test]
fn an_idle_job_shows_the_kind_of_the_run_it_names() {
    let t = Tools::new("kinds");
    let file = json!({"state": "idle", "kind": "nightly", "tag": "v1.0.1", "lastDone": {"tag": "v1.0.1", "state": "passed", "at": "2026-10-07T10:03:00", "kind": "changed"}});
    assert_eq!(job_at(&t, file, "").kind, "changed");
    let running = json!({"state": "running", "kind": "nightly", "tag": "v1.0.2", "since": "2026-10-07T10:40:00", "lastDone": {"tag": "v1.0.1", "state": "passed", "at": "2026-10-07T10:03:00", "kind": "changed"}});
    let got = job_at(&t, running, "");
    assert_eq!(
        (
            got.kind.as_str(),
            got.state,
            got.minutes,
            got.since.as_str()
        ),
        ("nightly", JobState::Running, Some(10), "10:40")
    );
}

/// A paused job ran nothing: it has no result and no release to name, whatever lastDone and the newest tag say (2026-11-05: the
/// Notifications said "The tests job failed on v1.291.2: 0 tests" for a job paused since 2026-11-02)
#[test]
fn a_paused_job_reads_paused_with_no_result_and_no_tag() {
    let t = Tools::new("pausedjob");
    let file = json!({"state": "paused", "tag": "v1.291.2", "failed": [], "lastDone": {"tag": "v1.278.0", "state": "failed", "at": "2026-10-07T10:00:00"}});
    let got = job_at(&t, file.clone(), "");
    assert_eq!(
        (got.state, got.result, got.tag.as_str(), got.failed.len()),
        (JobState::Paused, None, "", 0)
    );
    t.file("state/tests-job.json", &file.to_string());
    let off: Result<Vec<Proc>, Error> = Ok(ps_lines("  1 0 5 /sbin/launchd\n"));
    let around = testsjob::Around {
        now: Timestamp::now(),
        latest: "",
        failing_now: 0,
        rerunning: None,
    };
    let got = testsjob::read_at(
        &mut Kept::default(),
        &t.path().join("state/tests-job.json"),
        &[],
        &off,
        &around,
    )
    .unwrap();
    assert_eq!(
        (got.state, got.result, got.tag.as_str()),
        (JobState::Paused, None, ""),
        "paused with the process off"
    );
}

/// A paused job sends no "tests job failed" note (the job comes from the reader, as the runner's file gives it); a failed one does
#[test]
fn a_paused_job_sends_no_tests_job_note() {
    let note = "The tests job failed";
    let t = Tools::new("pausednote");
    let file = json!({"state": "paused", "tag": "v1.291.2", "failed": [], "lastDone": {"tag": "v1.278.0", "state": "failed", "at": "2026-10-07T10:00:00"}});
    let mut r = common::quiet();
    r["tests_job"] = json!(Ok::<_, String>(job_at(&t, file, "")));
    let h = drawn_from(Board::new(r.clone()), WIDE);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "a paused job leaves Notifications with nothing to say"
    );
    common::tests_job(&mut r, |j| {
        j.state = JobState::Failed;
        j.result = Some(Outcome::Failed);
        j.tag = "v1.291.2".into();
    });
    let mut h = drawn_from(Board::new(r), WIDE);
    common::fold(&mut h, "Notifications");
    h.get_by_label_contains(note);
}

#[test]
fn a_release_cuts_suite_reads_as_a_run_of_its_main_commit() {
    let t = Tools::new("cutsuite");
    let log = [
        "09:00 tests main abc1234: the full suite, for the release",
        "09:30   suite abc1234: ALL CHECKS PASSED (Ran 900 tests in 1.0s) · 30 min",
        "09:31 tests main abc1234: passed",
    ];
    let got = job(&t, None, &log, JOB).unwrap();
    assert_eq!(
        (got.state, got.tag.as_str(), got.result, got.failed.len()),
        (JobState::Passed, "main abc1234", Some(Outcome::Passed), 0)
    );
}

/// 2026-11-14: only a page test failed on main 16df480 (parked, the release went), yet the file said failed with no test: "0 tests"
#[test]
fn a_run_where_only_page_tests_failed_names_them_and_says_so() {
    use prw_dev::testsjob::state::{JobFile, Step};
    let now = jiff::civil::date(2026, 10, 7)
        .at(10, 45, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap();
    let page = "prw::testsuite::chrome::ui_kit::the_ui_kit_renders_clean_in_every_theme";
    let running = JobFile::next(&json!(null), Step::Running, "main 16df480", "nightly", &now);
    assert_eq!(running["pages"], json!(null));
    let file = JobFile::next(&running, Step::Pages, "main 16df480", page, &now);
    assert_eq!(
        (&file["state"], &file["failed"], &file["pages"]),
        (&json!("failed"), &json!([page]), &json!(true))
    );
    let got = job_at(&Tools::new("pagesonly"), file.clone(), "");
    assert_eq!(
        (got.result, got.pages, got.failed),
        (
            Some(Outcome::Failed),
            true,
            vec![test(page, "", Queued::No)]
        )
    );
    let again = JobFile::next(&file, Step::Running, "main 2222222", "nightly", &now);
    assert_eq!(again["pages"], json!(null), "a new run starts clean");
    let real = JobFile::next(
        &running,
        Step::Failed,
        "main 16df480",
        "prw::testsuite::status::the_x",
        &now,
    );
    assert!(!job_at(&Tools::new("realfail"), real, "").pages);
}
