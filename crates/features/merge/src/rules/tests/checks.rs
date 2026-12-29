use prw_core::githost::Why;
use prw_core::reach::Reach;
use prw_pr::picture::{Checks as Required, Drafter, FailedCheck};
use prw_types::CommitSha;

use super::*;

const RUN: &str = "https://github.com/acme/orders/actions/runs/555/job/9";

fn sha(s: &str) -> CommitSha {
    s.parse().unwrap()
}

fn red(url: &str) -> Picture {
    Picture {
        key: "orders#167".into(),
        mine: true,
        head: "a000167".parse().ok(),
        base: "main".into(),
        checks: Required {
            failing: 1,
            rows: vec![FailedCheck {
                name: "test".into(),
                url: url.into(),
                ..FailedCheck::default()
            }],
            ..Required::default()
        },
        check_flags: prw_pr::picture::CheckFlags {
            rerun_due: true,
            main_red: false,
            ..Default::default()
        },
        ..Picture::default()
    }
}

#[test]
fn red_filters_to_mine_open_non_draft_with_failing_checks() {
    let ok = red(RUN);
    assert!(ChecksRule::red(&ok));
    let checks = [
        (|p: &mut Picture| p.mine = false) as fn(&mut Picture),
        |p| p.flags.draft = true,
        |p| p.merged = true,
        |p| p.closed = true,
    ];
    for mutator in checks {
        let mut bad = ok.clone();
        mutator(&mut bad);
        assert!(!ChecksRule::red(&bad));
    }
}

#[test]
fn rerun_skips_non_actions_and_omits_marker_when_any_missed() {
    let pic = red("https://ci.example.com/build/9");
    let read = ReadAt::of(
        Some(sha("a000167")),
        1,
        RerunSnap {
            key: "orders#167".into(),
            picture: pic,
        },
    )
    .unwrap();
    let d = ChecksRule::decide_rerun(&read, &["555".into()], &[], 100);
    assert!(matches!(d.changes[0], Change::NoteText { kind: RERUN, .. }));

    let read = ReadAt::of(
        Some(sha("a000167")),
        1,
        RerunSnap {
            key: "orders#167".into(),
            picture: red(RUN),
        },
    )
    .unwrap();
    let missed = ChecksRule::decide_rerun(
        &read,
        &["555".into()],
        &[ChecksRule::classify_rerun(
            "555",
            &Wrote::Unreached(Why("no network".into())),
        )],
        100,
    );
    assert_eq!(missed.changes, Vec::new());

    let done = ChecksRule::decide_rerun(
        &read,
        &["555".into()],
        &[ChecksRule::classify_rerun(
            "555",
            &Wrote::Done(String::new()),
        )],
        100,
    );
    assert_eq!(done.changes.len(), 2);
}

#[test]
fn only_an_answer_that_says_no_is_a_refused_list() {
    let no_json = || serde_json::from_str::<u8>("<html>").unwrap_err();
    let kinds = [
        (HostError::Gone("Not Found (HTTP 404)".into()), true),
        (HostError::Said("Forbidden (HTTP 403)".into()), true),
        (HostError::NoProgram, false),
        (HostError::LoginUnknown, false),
        (HostError::TimedOut, false),
        (HostError::Halted("was stopped".into()), false),
        (
            HostError::Unreached {
                reach: Reach::Turned,
                why: "rate limit".into(),
            },
            false,
        ),
        (HostError::NoNode("no node".into()), false),
        (
            HostError::NotModified("Not Modified (HTTP 304)".into()),
            false,
        ),
        (
            HostError::Garbled {
                what: "acme/orders".into(),
                why: no_json(),
            },
            false,
        ),
        (HostError::NotJson, false),
        (
            HostError::Json {
                step: "runs",
                why: no_json(),
            },
            false,
        ),
    ];
    for (why, refused) in kinds {
        assert_eq!(ChecksRule::refused_list(&why), refused, "{why:?}");
    }
}

#[test]
fn rerun_plan_and_session_start_handle_guards_and_rerun_twice_idempotently() {
    let mut not_mine = red(RUN);
    not_mine.mine = false;
    let (_, msg) = ChecksRule::rerun_plan(Some(&not_mine), "o#1", "o #1", "test", true)
        .err()
        .unwrap();
    assert!(msg.contains("is not one of your open PRs"), "{msg}");

    let mut green = red(RUN);
    green.checks.failing = 0;
    green.checks.rows.clear();
    let (_, msg) = ChecksRule::rerun_plan(Some(&green), "o#1", "o #1", "test", true)
        .err()
        .unwrap();
    assert!(msg.contains("does not fail now"), "{msg}");

    let mut no_head = red(RUN);
    no_head.head = None;
    let plan = ChecksRule::rerun_plan(Some(&no_head), "o#1", "o #1", "test", true).unwrap();
    assert_eq!(plan.head, "");

    let start_snap = SessionStartSnap {
        key: "orders#167".into(),
        pr_state: Pr::CheckFailing,
        hands_over: true,
        claim: None,
        held_by: Some("check167".into()),
    };
    assert_eq!(
        ChecksRule::decide_session_start(&start_snap).actions,
        vec![CheckSessionAction::Log(
            "orders#167: check167 holds it already".into()
        )]
    );

    let table = prw_pr::pr::table();
    let try_first = ChecksRule::decide_try_again("o#1", Pr::YourCall, 3, true, &table);
    assert_eq!(try_first.changes.len(), 1);
    let try_second = ChecksRule::decide_try_again("o#1", Pr::CheckFailing, 4, true, &table);
    assert_eq!(try_second.changes, Vec::new());
}

#[test]
fn main_red_note_follows_blocked_state() {
    assert!(matches!(
        ChecksRule::decide_main("orders:rel", Some(true)).changes[0],
        Change::NoteText { kind: MAIN_RED, .. }
    ));
    assert!(matches!(
        ChecksRule::decide_main("orders:rel", Some(false)).changes[0],
        Change::Clear { kind: MAIN_RED, .. }
    ));
    assert_eq!(
        ChecksRule::decide_main("orders:rel", None).changes,
        Vec::new()
    );
}

#[test]
fn a_pr_with_no_failing_check_is_not_red() {
    let mut green = red(RUN);
    green.checks.failing = 0;
    assert!(!ChecksRule::red(&green));
}

#[test]
fn a_red_pr_reruns_nothing_before_its_rerun_is_due_or_while_main_is_red() {
    let read_of = |picture: Picture| {
        ReadAt::of(
            Some(sha("a000167")),
            1,
            RerunSnap {
                key: "orders#167".into(),
                picture,
            },
        )
        .unwrap()
    };
    let due = ChecksRule::decide_rerun(&read_of(red(RUN)), &[], &[], 100);
    assert_eq!(
        due.changes,
        vec![Change::NoteText {
            kind: RERUN,
            key: "orders#167".into(),
            value: "a000167".into(),
        }]
    );

    let mut not_due = red(RUN);
    not_due.check_flags.rerun_due = false;
    let waits = ChecksRule::decide_rerun(&read_of(not_due), &[], &[], 100);
    assert_eq!(waits.changes, Vec::new());

    let mut main_red = red(RUN);
    main_red.check_flags.main_red = true;
    let held = ChecksRule::decide_rerun(&read_of(main_red), &[], &[], 100);
    assert_eq!(held.changes, Vec::new());
}

#[test]
fn a_rerun_press_on_a_merged_or_closed_pr_says_it_is_not_open_whatever_the_check() {
    let mut merged = red(RUN);
    merged.merged = true;
    let mut closed = red(RUN);
    closed.closed = true;
    for pic in [merged, closed] {
        let (_, msg) = ChecksRule::rerun_plan(Some(&pic), "o#1", "o #1", "lint", true)
            .err()
            .unwrap();
        assert!(msg.contains("is not one of your open PRs"), "{msg}");
    }
}

#[test]
fn app_created_draft_is_red_and_reruns_while_user_opened_draft_is_skipped() {
    let mut app_draft = red(RUN);
    app_draft.flags.draft = true;
    app_draft.drafter = Drafter::App;
    assert!(ChecksRule::red(&app_draft));

    let mut user_draft = red(RUN);
    user_draft.flags.draft = true;
    user_draft.drafter = Drafter::You;
    assert!(!ChecksRule::red(&user_draft));

    let read_of = |picture: Picture| {
        ReadAt::of(
            Some(sha("a000167")),
            1,
            RerunSnap {
                key: "orders#167".into(),
                picture,
            },
        )
        .unwrap()
    };

    let app_decision = ChecksRule::decide_rerun(&read_of(app_draft), &[], &[], 100);
    assert_eq!(
        app_decision.changes,
        vec![Change::NoteText {
            kind: RERUN,
            key: "orders#167".into(),
            value: "a000167".into(),
        }]
    );

    let user_decision = ChecksRule::decide_rerun(&read_of(user_draft), &[], &[], 100);
    assert_eq!(user_decision.changes, Vec::new());
}
