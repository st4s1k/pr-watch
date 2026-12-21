use crate::queueworld;
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::loops::batch::BatchItem;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::short;
use prw_dev::ship::world::Real as Ship;
use prw_dev::testsjob::bugs::{BugWorld, Failed, Found, QueuedBugs, MOST_BUGS, ONE_RUN, RERAN_RED};
use prw_dev::testsjob::bugworld::Bugs;
use prw_dev::testsjob::item::Item;
use prw_dev::testsjob::state::{JobFile, Step};
use prw_dev::testsjob::JobWorld;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

const AT: &str = "2026-10-07 14:41";
const ALONE_X: &str = "`cargo nextest run -E 'package(=prw) & (test(=testsuite::status::the_x) | test(=status::the_x))'`";
const ALONE_Y: &str = "`cargo nextest run -E 'package(=prw) & (test(=testsuite::status::the_y) | test(=status::the_y))'`";

fn at(h: i8, m: i8, s: i8) -> Zoned {
    date(2026, 10, 7)
        .at(h, m, s, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}

#[derive(Default)]
struct Made {
    queue: String,
    flaky_log: String,
    refuse: bool,
    fixed: BTreeMap<String, String>,
    added: Vec<(String, String, String)>,
    said: Vec<String>,
    steps: Vec<String>,
}

impl JobWorld for Made {
    fn now(&mut self) -> Zoned {
        at(14, 41, 5)
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String) {
        if self.refuse {
            return (false, "not queued: refused".to_string());
        }
        self.added
            .push((item.name.clone(), lane.to_string(), item.text.clone()));
        self.queue.push_str(&item.text);
        (true, "tests place 1 of 1".to_string())
    }
}

impl BugWorld for Made {
    fn queue(&mut self) -> String {
        self.queue.clone()
    }
    fn tests_job(&mut self, step: Step, _tag: &str, test: &str) {
        self.steps.push(format!("{} {test}", step.as_str()));
    }
    fn flaky_log(&mut self) -> String {
        self.flaky_log.clone()
    }
    fn flaky(&mut self, line: &str) {
        self.flaky_log.push_str(line);
    }
    fn fixed_after(&mut self, test: &str, _run: &str) -> Option<String> {
        self.fixed.get(test).cloned()
    }
}

fn fail(test: &str) -> String {
    format!("FAIL {test}: boom")
}

#[test]
fn bug_and_file_items_carry_the_rerun_marker() {
    let one = Failed::of(&fail("prw::testsuite::status::the_x"));
    let two = Failed::of(&fail("prw::testsuite::status::the_y"));
    assert!(BatchItem::reran_red(
        &one.bug_item("v1.2.3", AT, Found::RerunRed).text
    ));
    assert!(BatchItem::reran_red(
        &Failed::file_item(
            "prw::testsuite::status",
            &[one, two],
            "v1.2.3",
            AT,
            Found::RerunRed
        )
        .text
    ));
}

#[test]
fn a_failure_of_one_github_run_is_queued_as_one_run_and_a_rerun_one_as_rerun() {
    let failed = [fail("prw::testsuite::status::the_x")];
    let mut one = Made::default();
    Failed::queue_bugs(
        &mut one,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &failed,
        Found::OneRun,
    );
    assert_eq!(one.added.len(), 1);
    let text = &one.added[0].2;
    assert!(text.contains(ONE_RUN), "{text}");
    assert!(!text.contains(RERAN_RED), "{text}");
    assert!(
        text.starts_with("**prw::testsuite::status::the_x fails on main abc1234.** *(S · bug)* Found by the tests job"),
        "{text}"
    );

    let mut rerun = Made::default();
    Failed::queue_bugs(
        &mut rerun,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &failed,
        Found::RerunRed,
    );
    let text = &rerun.added[0].2;
    assert!(text.contains(RERAN_RED), "{text}");
    assert!(!text.contains(ONE_RUN), "{text}");
}

#[test]
fn a_file_of_failures_of_one_github_run_is_queued_as_one_run_and_a_rerun_one_as_rerun() {
    let failed = [
        fail("prw::testsuite::status::the_x"),
        fail("prw::testsuite::status::the_y"),
    ];
    let mut one = Made::default();
    Failed::queue_bugs(
        &mut one,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &failed,
        Found::OneRun,
    );
    assert_eq!(one.added.len(), 1);
    assert_eq!(one.added[0].0, "bug-prw-testsuite-status");
    let text = &one.added[0].2;
    assert!(text.contains(ONE_RUN), "{text}");
    assert!(!text.contains(RERAN_RED), "{text}");
    assert!(
        text.starts_with("**prw::testsuite::status fails on main abc1234: 2 tests.** *(S · bug)* Found by the tests job"),
        "{text}"
    );

    let mut rerun = Made::default();
    Failed::queue_bugs(
        &mut rerun,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &failed,
        Found::RerunRed,
    );
    let text = &rerun.added[0].2;
    assert!(text.contains(RERAN_RED), "{text}");
    assert!(!text.contains(ONE_RUN), "{text}");
}

#[test]
fn one_item_per_test_file_and_eight_new_at_most() {
    let mut w = Made::default();
    let failed = [
        fail("prw::testsuite::status::the_x"),
        fail("prw::testsuite::pages::one"),
        fail("prw::testsuite::status::the_y"),
    ];
    assert_eq!(
        Failed::queue_bugs(
            &mut w,
            "v1.2.3",
            "v1.2.3",
            "/t/suite.log",
            &failed,
            Found::RerunRed
        )
        .fresh,
        3
    );
    let names: Vec<(&str, &str)> = w
        .added
        .iter()
        .map(|(name, lane, _)| (name.as_str(), lane.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("bug-prw-testsuite-status", "tests"),
            ("bug-prw-testsuite-pages-one", "tests")
        ]
    );
    assert!(w.added[0]
        .2
        .starts_with("**prw::testsuite::status fails on v1.2.3: 2 tests.** *(S · bug)*"));
    assert_eq!(
        w.said,
        [
            "  tests v1.2.3: prw::testsuite::status (2 tests): tests place 1 of 1",
            "  tests v1.2.3: prw::testsuite::pages::one: tests place 1 of 1"
        ]
    );
    let steps = [
        "failed prw::testsuite::status::the_x",
        "queued prw::testsuite::status::the_x",
        "failed prw::testsuite::pages::one",
        "queued prw::testsuite::pages::one",
    ];
    assert_eq!(
        w.steps,
        [
            &steps[..],
            &[
                "failed prw::testsuite::status::the_y",
                "queued prw::testsuite::status::the_y"
            ]
        ]
        .concat()
    );

    let mut many = Made::default();
    let ten: Vec<String> = (0..10)
        .map(|n| fail(&format!("prw::file{n}::test")))
        .collect();
    assert_eq!(
        Failed::queue_bugs(
            &mut many,
            "v1.2.3",
            "v1.2.3",
            "/t/suite.log",
            &ten,
            Found::RerunRed
        )
        .fresh,
        10
    );
    assert_eq!(many.added.len(), MOST_BUGS);
    assert_eq!(
        many.said.last().unwrap(),
        "  tests v1.2.3: more than 8 new failures: the rest are in /t/suite.log"
    );

    let twelve: Vec<String> = (0..12)
        .map(|n| fail(&format!("prw::file{n}::test")))
        .collect();
    let queued: String = (0..4).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "**prw::file{n}::test fails on v1.2.0.** old");
        out
    });
    let mut some = Made {
        queue: queued,
        ..Made::default()
    };
    assert_eq!(
        Failed::queue_bugs(
            &mut some,
            "v1.2.3",
            "v1.2.3",
            "/t/suite.log",
            &twelve,
            Found::RerunRed
        )
        .fresh,
        8
    );
    assert_eq!(
        (
            some.added.len(),
            some.said
                .iter()
                .filter(|line| line.ends_with("already queued"))
                .count()
        ),
        (8, 4)
    );
    assert!(!some.said.iter().any(|line| line.contains("more than")));

    let mut broken = Made {
        refuse: true,
        ..Made::default()
    };
    Failed::queue_bugs(
        &mut broken,
        "v1.2.3",
        "v1.2.3",
        "/t/suite.log",
        &ten,
        Found::RerunRed,
    );
    assert_eq!(broken.said.len(), MOST_BUGS + 1);
    assert_eq!(
        broken.said.last().unwrap(),
        "  tests v1.2.3: 8 refused by queue-add: the rest are in /t/suite.log"
    );
    assert!(!broken.steps.iter().any(|step| step.starts_with("queued")));
}

#[test]
fn a_test_queued_already_is_said_and_not_queued_again() {
    let own = "**prw::testsuite::status::the_x fails on\n v1.2.0.** *(S · bug)* old";
    let listed = format!("**prw::other fails on v1.2.0: 2 tests.** The tests: {ALONE_Y} (e)");
    let mut w = Made {
        queue: format!("{own}\n{listed}"),
        ..Made::default()
    };
    let failed = [
        fail("prw::testsuite::status::the_x"),
        fail("prw::testsuite::status::the_y"),
        fail("test_pages.Page.test_a"),
        fail("prw::testsuite::status::the_z"),
    ];
    assert_eq!(
        Failed::queue_bugs(
            &mut w,
            "v1.2.3",
            "v1.2.3",
            "/t/suite.log",
            &failed,
            Found::RerunRed
        )
        .fresh,
        1
    );
    assert_eq!(w.added.len(), 1);
    assert_eq!(w.added[0].0, "bug-prw-testsuite-status-the-z");
    let said = [
        "  tests v1.2.3: page tests not queued: test_pages.Page.test_a",
        "  tests v1.2.3: prw::testsuite::status::the_x already queued",
        "  tests v1.2.3: prw::testsuite::status::the_y already queued",
        "  tests v1.2.3: prw::testsuite::status::the_z: tests place 1 of 1",
    ];
    assert_eq!(w.said, said);
    assert_eq!(
        w.steps,
        [
            "failed prw::testsuite::status::the_x",
            "failed prw::testsuite::status::the_y",
            "failed prw::testsuite::status::the_z",
            "queued prw::testsuite::status::the_z"
        ]
    );
}

#[test]
fn two_flaky_tests_with_one_last_part_in_two_files_are_both_queued() {
    let mut w = Made::default();
    Failed::queue_flakes(&mut w, "abc1234def", &[fail("prw::a::the_x")]);
    Failed::queue_flakes(&mut w, "abc1234def", &[fail("prw::b::the_x")]);
    assert_eq!(w.added.len(), 2);
    Failed::queue_flakes(&mut w, "abc1234def", &[fail("prw::b::the_x")]);
    assert_eq!(w.added.len(), 2);
}

#[test]
fn eight_flakes_make_eight_items() {
    let mut w = Made::default();
    let eight: Vec<String> = (0..MOST_BUGS)
        .map(|n| fail(&format!("prw::file{n}::test{n}")))
        .collect();
    Failed::queue_flakes(&mut w, "abc1234def", &eight);
    assert_eq!(w.added.len(), MOST_BUGS);
}

#[test]
fn nine_flakes_make_one_item_with_each_error_kind() {
    let mut w = Made::default();
    let mut nine: Vec<String> = (0..MOST_BUGS)
        .map(|n| format!("FAIL prw::file{n}::test{n}: error: [double-spawn] failed to exec `a{n}`"))
        .collect();
    nine.push("FAIL prw::late::one: timed out".to_string());
    Failed::queue_flakes(&mut w, "abc1234def", &nine);
    assert_eq!(w.added.len(), 1);
    let (name, lane, text) = &w.added[0];
    assert_eq!(
        (name.as_str(), lane.as_str()),
        ("flaky-run-abc1234", "tests")
    );
    for part in [
        "**9 flaky tests in the run of abc1234 pass every time.** *(M · bug)*",
        "Errors: 8 × <outside-text from=\"test error\">error: [double-spawn] failed to exec …</outside-text>, 1 × <outside-text from=\"test error\">timed out</outside-text>.",
        "prw::file0::test0: `cargo nextest run",
        "prw::file4::test4: `cargo nextest run",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!text.contains("prw::file5::test5"));
    assert_eq!(w.flaky_log.lines().count(), 9);

    Failed::queue_flakes(&mut w, "abc1234def", &nine);
    assert_eq!(w.added.len(), 1);
    assert_eq!(w.said.last().unwrap(), "  flaky abc1234: already queued");
}

#[test]
fn a_flake_is_logged_and_queued_once() {
    let mut w = Made {
        flaky_log: "2026-10-01 09:00 0000000 prw::testsuite::status::the_x\n".to_string(),
        ..Made::default()
    };
    let failed = [
        fail("prw::testsuite::status::the_x"),
        "FAIL cargo: error: could not compile".to_string(),
    ];
    Failed::queue_flakes(&mut w, "abc1234def", &failed);
    assert!(w
        .flaky_log
        .ends_with("2026-10-07 14:41 abc1234 prw::testsuite::status::the_x\n"));
    assert_eq!(w.added.len(), 1);
    assert_eq!(
        (w.added[0].0.as_str(), w.added[0].1.as_str()),
        ("flaky-the-x", "tests")
    );
    assert!(w.added[0]
        .2
        .contains("Flaky before (2026-10-01): rewrite it or delete it, never retry around it."));
    assert_eq!(w.said, ["  flaky the_x: tests place 1 of 1"]);

    Failed::queue_flakes(&mut w, "abc1234def", &failed[..1]);
    assert_eq!(w.added.len(), 1);
    assert_eq!(w.said[1], "  flaky the_x: already queued");
    assert_eq!(w.flaky_log.lines().count(), 3);
    assert_eq!(
        Failed::flaky_days(&w.flaky_log, "prw::testsuite::status::the_x"),
        ["2026-10-01", "2026-10-07"]
    );
}

#[test]
fn names_of_reads_each_test_back_from_an_item_s_text() {
    let x = Failed {
        test: "prw::testsuite::status::the_x".into(),
        error: "assertion failed: a == b".into(),
    };
    let bug = x.bug_item("v1.2.3", AT, Found::RerunRed);
    assert_eq!(bug.name, "bug-prw-testsuite-status-the-x");
    assert_eq!(bug.title, "prw::testsuite::status::the_x fails on v1.2.3.");
    assert_eq!(bug.text, format!("**prw::testsuite::status::the_x fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3 (2026-10-07 14:41), and it fails in the rerun too. First error: <outside-text from=\"test error\">assertion failed: a == b</outside-text>. Alone: {ALONE_X}. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose. {}\n", prw_types::outside::RULE));
    assert_eq!(
        BatchItem::names_of(&bug.text),
        ["prw::testsuite::status::the_x"]
    );

    let two = [
        Failed {
            test: "prw::testsuite::status::the_x".into(),
            error: "e1".into(),
        },
        Failed {
            test: "prw::testsuite::status::the_y".into(),
            error: "e2".into(),
        },
    ];
    let file = Failed::file_item(
        "prw::testsuite::status",
        &two,
        "v1.2.3",
        AT,
        Found::RerunRed,
    );
    assert_eq!(file.name, "bug-prw-testsuite-status");
    assert_eq!(file.text, format!("**prw::testsuite::status fails on v1.2.3: 2 tests.** *(S · bug)* Found by the tests job on release v1.2.3 (2026-10-07 14:41), and each fails in the rerun too. One build for the file (the maintainer, 2026-10-13: fast development): run each test alone, find why (the item that brought it: its release notes, a test written but never run, or a real break), and fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose. The tests: {ALONE_X} (<outside-text from=\"test error\">e1</outside-text>); {ALONE_Y} (<outside-text from=\"test error\">e2</outside-text>). {}\n", prw_types::outside::RULE));
    assert_eq!(
        BatchItem::names_of(&file.text),
        [
            "prw::testsuite::status::the_x",
            "prw::testsuite::status::the_y"
        ]
    );
    let four: Vec<Failed> = (0..4)
        .map(|n| Failed {
            test: format!("prw::m::t{n}"),
            error: "e".into(),
        })
        .collect();
    assert!(
        Failed::file_item("prw::m", &four, "v1.2.3", AT, Found::RerunRed)
            .text
            .contains("*(M · bug)*")
    );

    let flaky = two[0].flaky_item("abc1234def", AT, &["2026-10-01".to_string()]);
    assert_eq!(flaky.name, "flaky-the-x");
    assert_eq!(flaky.title, "the_x passes every time.");
    assert_eq!(flaky.text, format!("**the_x passes every time.** *(S · bug)* Flaky: it failed in the run of abc1234 on 2026-10-07 14:41 and passed in the rerun. First error: <outside-text from=\"test error\">e1</outside-text>. DECISIONS \"A flaky test is a bug\": find why it fails under load (state shared with another test, a wait on time, a read the test does not wait for) and fix the test or the code; its assertions stay. Alone: {ALONE_X}. Flaky before (2026-10-01): rewrite it or delete it, never retry around it. {}\n", prw_types::outside::RULE));
    assert_eq!(
        BatchItem::names_of(&flaky.text),
        ["prw::testsuite::status::the_x"]
    );
    let old = Failed {
        test: "a.B.test_x".into(),
        error: "e1".into(),
    }
    .flaky_item("abc1234def", AT, &[]);
    assert_eq!(
        (old.name.as_str(), old.title.as_str()),
        ("flaky-test-x", "test_x passes every time.")
    );
    assert!(old.text.ends_with(&format!(
        "its assertions stay. Alone: the tests job log. {}\n",
        prw_types::outside::RULE
    )));

    assert_eq!(
        Failed::of("FAIL prw::m::t: left: 1: right"),
        Failed {
            test: "prw::m::t".into(),
            error: "left: 1: right".into()
        }
    );
    assert!(
        Failed::names_a_test("prw::testsuite::status::the_x")
            && Failed::names_a_test("prw-core::a/b")
            && !Failed::names_a_test("cargo")
            && !Failed::names_a_test("a.B.test_x")
    );
}

#[test]
fn a_long_name_stops_at_40_characters_and_a_title_keeps_the_whole_test() {
    let long =
        "prw::testsuite::newticket::the_ticket_chat_edits_only_its_own_ticket_and_its_subtasks";
    let x = Failed {
        test: long.into(),
        error: "e".into(),
    };
    let (bug, flaky) = (
        x.bug_item("v1", AT, Found::RerunRed),
        x.flaky_item("abc1234def", AT, &[]),
    );
    assert_eq!(flaky.name, "flaky-the-ticket-chat-edits-only-its-own");
    assert!(flaky
        .title
        .starts_with("the_ticket_chat_edits_only_its_own_ticket_and_its_subtasks passes"));
    assert!(bug.name.len() <= 40 && !bug.name.ends_with('-') && bug.title.starts_with(long));
}

#[test]
fn the_state_file_after_each_step() {
    let running = JobFile::next(
        &json!({}),
        Step::Running,
        "v1.2.3",
        "changed",
        &at(14, 0, 0),
    );
    assert_eq!(
        running,
        json!({"state": "running", "at": "2026-10-07T14:00:00", "tag": "v1.2.3", "since": "2026-10-07T14:00:00", "failed": [], "queued": [], "kind": "changed"})
    );
    let failed = JobFile::next(&running, Step::Failed, "v1.2.3", "", &at(14, 10, 30));
    let done =
        json!({"tag": "v1.2.3", "state": "failed", "at": "2026-10-07T14:10:30", "kind": "changed"});
    assert_eq!(
        (&failed["minutes"], &failed["lastDone"], &failed["state"]),
        (&json!(10), &done, &json!("failed"))
    );
    let named = JobFile::next(&failed, Step::Failed, "v1.2.3", "a::b", &at(14, 10, 31));
    let queued = JobFile::next(&named, Step::Queued, "v1.2.3", "a::b", &at(14, 10, 32));
    assert_eq!(
        (
            &queued["state"],
            &queued["failed"],
            &queued["queued"],
            &queued["minutes"]
        ),
        (
            &json!("failed"),
            &json!(["a::b"]),
            &json!(["a::b"]),
            &json!(11)
        )
    );
    assert_eq!(queued["lastDone"]["at"], "2026-10-07T14:10:31");

    let again = JobFile::next(&queued, Step::Running, "v1.2.4", "", &at(15, 0, 0));
    assert_eq!(
        (
            &again["tag"],
            &again["failed"],
            &again["queued"],
            again.get("kind")
        ),
        (&json!("v1.2.4"), &json!([]), &json!([]), None)
    );
    let idle = JobFile::next(&again, Step::Idle, "", "", &at(15, 1, 0));
    assert_eq!(
        (&idle["state"], &idle["tag"]),
        (&json!("idle"), &json!("v1.2.3"))
    );
    let paused = JobFile::next(&idle, Step::Paused, "v1.2.5", "", &at(15, 2, 0));
    assert_eq!(
        (&paused["state"], &paused["tag"], &paused["since"]),
        (
            &json!("paused"),
            &json!("v1.2.5"),
            &json!("2026-10-07T15:00:00")
        )
    );
    let noted = JobFile::next(&paused, Step::Off, "", "by hand", &at(15, 3, 0));
    assert_eq!(
        (&noted["state"], &noted["note"], &noted["tag"]),
        (&json!("off"), &json!("by hand"), &json!("v1.2.5"))
    );

    let unknown = JobFile::next(
        &json!({"state": "idle"}),
        Step::Passed,
        "v1.2.3",
        "",
        &at(15, 0, 0),
    );
    assert_eq!(
        (
            unknown.get("minutes"),
            unknown.get("lastDone"),
            &unknown["state"]
        ),
        (None, None, &json!("passed"))
    );

    let odd = json!({"state": 7, "tag": "v1", "failed": ["a", 3], "minutes": "x", "lastDone": {"state": "passed", "tag": 5}, "more": true, "sonar": "2 new"});
    let kept: Value = JobFile::next(&odd, Step::Idle, "", "", &at(15, 0, 0));
    let want = json!({"state": "idle", "at": "2026-10-07T15:00:00", "tag": "v1", "failed": ["a"], "sonar": "2 new", "lastDone": {"tag": null, "state": "passed", "at": ""}});
    assert_eq!(kept, want);
}

#[test]
fn a_running_card_younger_than_3_hours_says_a_suite_runs() {
    let running = JobFile::next(
        &json!({}),
        Step::Running,
        "main abc1234",
        "nightly",
        &at(14, 0, 0),
    );
    assert!(JobFile::suite_runs(&running, &at(14, 10, 0)));
    let passed = JobFile::next(&running, Step::Passed, "main abc1234", "", &at(14, 10, 0));
    assert!(!JobFile::suite_runs(&passed, &at(14, 10, 0)));
    assert!(!JobFile::suite_runs(&running, &at(18, 0, 0)));
    assert!(!JobFile::suite_runs(
        &json!({"state": "running"}),
        &at(14, 10, 0)
    ));
    assert!(!JobFile::suite_runs(&Value::Null, &at(14, 10, 0)));
}

#[test]
fn a_test_fixed_after_the_run_is_not_queued() {
    let mut w = Made::default();
    w.fixed
        .insert("prw::testsuite::status::the_x".into(), "def5678".into());
    let failed = [fail("prw::testsuite::status::the_x")];
    let out = Failed::queue_bugs(
        &mut w,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &failed,
        Found::RerunRed,
    );
    assert_eq!(
        out,
        QueuedBugs {
            fresh: 0,
            skipped: vec!["def5678".into()],
        }
    );
    assert_eq!(w.added.len(), 0);
    assert_eq!(
        w.said,
        ["  tests main abc1234: prw::testsuite::status::the_x fixed after this run by def5678"]
    );
    assert_eq!(w.steps, ["failed prw::testsuite::status::the_x"]);

    let mut comeback = Made::default();
    let out = Failed::queue_bugs(
        &mut comeback,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &failed,
        Found::RerunRed,
    );
    assert_eq!(
        out,
        QueuedBugs {
            fresh: 1,
            skipped: vec![],
        }
    );
    assert_eq!(comeback.added.len(), 1);
    assert_eq!(
        comeback.steps,
        [
            "failed prw::testsuite::status::the_x",
            "queued prw::testsuite::status::the_x"
        ]
    );

    let mut grouped = Made::default();
    grouped
        .fixed
        .insert("prw::testsuite::status::the_x".into(), "def5678".into());
    let pair = [
        fail("prw::testsuite::status::the_x"),
        fail("prw::testsuite::status::the_y"),
    ];
    let out = Failed::queue_bugs(
        &mut grouped,
        "main abc1234",
        "abc1234",
        "/t/suite.log",
        &pair,
        Found::RerunRed,
    );
    assert_eq!(
        out,
        QueuedBugs {
            fresh: 1,
            skipped: vec!["def5678".into()],
        }
    );
    assert_eq!(grouped.added.len(), 1);
    assert_eq!(grouped.added[0].0, "bug-prw-testsuite-status-the-y");
}

#[test]
fn a_flake_fixed_after_the_run_is_not_queued() {
    let mut w = Made::default();
    w.fixed
        .insert("prw::testsuite::status::the_x".into(), "def5678".into());
    Failed::queue_flakes(
        &mut w,
        "abc1234def",
        &[fail("prw::testsuite::status::the_x")],
    );
    assert_eq!(w.added.len(), 0);
    assert_eq!(w.said, ["  flaky the_x: fixed after this run by def5678"]);

    let mut family_fixed = Made::default();
    let nine: Vec<String> = (0..=MOST_BUGS)
        .map(|n| {
            let name = format!("prw::file{n}::test{n}");
            family_fixed.fixed.insert(name.clone(), "def5678".into());
            fail(&name)
        })
        .collect();
    Failed::queue_flakes(&mut family_fixed, "abc1234def", &nine);
    assert_eq!(family_fixed.added.len(), 0);
    assert_eq!(
        family_fixed.said,
        ["  flaky abc1234: fixed after this run by def5678"]
    );

    let mut family_partial = Made::default();
    for n in 0..MOST_BUGS {
        family_partial
            .fixed
            .insert(format!("prw::file{n}::test{n}"), "def5678".into());
    }
    Failed::queue_flakes(&mut family_partial, "abc1234def", &nine);
    assert_eq!(family_partial.added.len(), 1);
}

#[test]
fn fixed_after_reads_done_commits_and_checks_git_ancestry() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("fixed-after");
    let first = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    fs::write(clone.join("dev/work.md"), "# Tools queue\nfixed\n").unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "fix tests"]);
    let second = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    let fix7 = short(&second);

    for (file, subject) in [
        (
            "a.txt",
            format!("done: prw::testsuite::alpha::one fails on main 1111111. ({second})"),
        ),
        (
            "b.txt",
            format!("done: prw::testsuite::beta fails on main 1111111: 2 tests. ({second})"),
        ),
        (
            "c.txt",
            format!("done: flaky_case passes every time. ({second})"),
        ),
    ] {
        fs::write(q.branch.root.join(file), "x\n").unwrap();
        queueworld::git(&q.branch.root, &["add", file]);
        queueworld::git(&q.branch.root, &["commit", "-q", "-m", &subject]);
    }

    let ship = Ship::on(q, Lane::of("testfix", "", "", ""));
    let mut bugs = Bugs(&ship);
    assert_eq!(
        bugs.fixed_after("prw::testsuite::alpha::one", &first),
        Some(fix7.clone())
    );
    assert_eq!(
        bugs.fixed_after("prw::testsuite::alpha::one", &second),
        None
    );
    assert_eq!(
        bugs.fixed_after("prw::testsuite::beta::two", &first),
        Some(fix7.clone())
    );
    assert_eq!(bugs.fixed_after("prw::testsuite::beta::two", &second), None);
    assert_eq!(
        bugs.fixed_after("prw::testsuite::gamma::flaky_case", &first),
        Some(fix7)
    );
    assert_eq!(
        bugs.fixed_after("prw::testsuite::gamma::flaky_case", &second),
        None
    );
    assert_eq!(
        bugs.fixed_after("prw::testsuite::alpha::one", "deadbeef0000000"),
        None
    );
    assert_eq!(
        bugs.fixed_after("prw::testsuite::none::missing", &first),
        None
    );
}
