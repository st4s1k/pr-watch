use prw_core::githost::CommitAuthor;
use prw_pr::readat::ReadAt;
use prw_push::lease::Leased;
use prw_store::decision::Change;
use prw_types::CommitSha;

use crate::attempt::Attempt;
use crate::guards::Skip;
use crate::rules::rebase::{EndGateOutcome, RebaseEndSnap, RebaseRule, WaitsSnap, START_KEPT};

fn end_read(snap: RebaseEndSnap, head: &str) -> ReadAt<RebaseEndSnap> {
    ReadAt::of(head.parse().ok(), 3, snap).unwrap()
}

#[test]
fn last_due_and_waits_reason_match_base_and_skipped_head() {
    let tip: CommitSha = "cccc333".parse().unwrap();
    assert!(!RebaseRule::last_due(
        "skipped",
        "aaaa111",
        "cccc333",
        "aaaa111",
        Some(&tip)
    ));
    assert!(RebaseRule::last_due(
        "skipped",
        "aaaa111",
        "bbbb222",
        "aaaa111",
        Some(&tip)
    ));
    assert!(RebaseRule::last_due(
        "rebased",
        "aaaa111",
        "cccc333",
        "aaaa111",
        Some(&tip)
    ));

    let skipped_wait = WaitsSnap {
        key: "orders#2".into(),
        by_check_or_job: true,
        last_due: false,
        under_key: Some("orders#1".into()),
        under_holds_branch: true,
        under_state_word: "In review".into(),
    };
    assert_eq!(
        RebaseRule::waits_reason(&skipped_wait).as_deref(),
        Some("not rebased, tried at this head and base")
    );

    let under_wait = WaitsSnap {
        by_check_or_job: false,
        ..skipped_wait
    };
    assert_eq!(
        RebaseRule::waits_reason(&under_wait).as_deref(),
        Some("orders#2 is built on orders#1, which is in review first")
    );
}

#[test]
fn end_gate_requires_read_head_clears_stale_start_and_is_pure() {
    let base_snap = RebaseEndSnap {
        kind: "rebase".into(),
        git_head: Some("aaaa111".parse().unwrap()),
        resolved_upstream: Some("bbbb222".parse().unwrap()),
        start_onto: "bbbb222".into(),
        login_confirmed: true,
        skip_reason: None,
        target_ended_why: None,
        rebase_open: Some(false),
    };

    let (dec_same, out_same) =
        RebaseRule::decide_end_gate(&end_read(base_snap, "aaaa111"), "orders#1");
    assert_eq!(
        out_same,
        EndGateOutcome::AlreadyOnBase {
            head: "aaaa111".parse().unwrap(),
        }
    );
    assert_eq!(
        dec_same.changes,
        vec![Change::Clear {
            kind: START_KEPT,
            key: "orders#1".into(),
        }]
    );

    let moved_snap = RebaseEndSnap {
        kind: "conflict".into(),
        git_head: Some("dddd444".parse().unwrap()),
        resolved_upstream: Some("eeee555".parse().unwrap()),
        start_onto: "bbbb222".into(),
        login_confirmed: true,
        skip_reason: Some(Skip::new("late", "skip".into())),
        target_ended_why: None,
        rebase_open: Some(false),
    };
    let (dec_moved, out_moved) =
        RebaseRule::decide_end_gate(&end_read(moved_snap, "aaaa111"), "orders#1");
    assert_eq!(out_moved, EndGateOutcome::BaseMoved);
    assert_eq!(dec_moved.changes.len(), 1);

    let ready_snap = RebaseEndSnap {
        kind: "rebase".into(),
        git_head: Some("dddd444".parse().unwrap()),
        resolved_upstream: Some("bbbb222".parse().unwrap()),
        start_onto: "bbbb222".into(),
        login_confirmed: true,
        skip_reason: None,
        target_ended_why: None,
        rebase_open: Some(false),
    };
    let (dec_ready, out_ready) =
        RebaseRule::decide_end_gate(&end_read(ready_snap, "aaaa111"), "orders#1");
    assert_eq!(dec_ready.changes, Vec::new());
    assert_eq!(out_ready, EndGateOutcome::ReadyToPush);
}

#[test]
fn end_gate_pushes_nothing_unless_git_said_the_rebase_ended() {
    for kind in ["rebase", "conflict"] {
        for open in [None, Some(true)] {
            let snap = RebaseEndSnap {
                kind: kind.into(),
                git_head: Some("aaaa111".parse().unwrap()),
                resolved_upstream: Some("eeee555".parse().unwrap()),
                start_onto: "bbbb222".into(),
                login_confirmed: false,
                skip_reason: None,
                target_ended_why: Some("merged".into()),
                rebase_open: open,
            };
            let (decision, outcome) =
                RebaseRule::decide_end_gate(&end_read(snap, "aaaa111"), "orders#1");
            assert_eq!(outcome, EndGateOutcome::StillOpen, "{kind} {open:?}");
            assert_eq!(decision.changes, Vec::new(), "{kind} {open:?}");
        }
    }
}

#[test]
fn lease_outcome_attempt_tail_and_foreign_authors() {
    let rebased = RebaseRule::decide_lease_outcome(Leased::Pushed, "rebase");
    assert!(rebased.pushed_ok);
    assert_eq!(rebased.said, "rebased");
    let lost = RebaseRule::decide_lease_outcome(Leased::Lost, "conflict");
    assert!(!lost.pushed_ok);
    assert_eq!(lost.said, "conflict lease lost");

    assert_eq!(RebaseRule::attempt_stopped_files(&Attempt::Clean), None);
    let files = vec!["a.rs".into()];
    assert_eq!(
        RebaseRule::attempt_stopped_files(&Attempt::Stopped(files.clone())),
        Some(files.as_slice())
    );
    assert_eq!(
        RebaseRule::check_tail("1\n2\n3\n", "cargo test", 2).detail,
        "2\n3"
    );

    let people = vec![
        CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        },
        CommitAuthor {
            login: None,
            email: "me@example.test".into(),
        },
        CommitAuthor {
            login: None,
            email: "other@example.test".into(),
        },
        CommitAuthor {
            login: "teammate".parse().ok(),
            email: "t@example.test".into(),
        },
    ];
    let me = "me".parse().ok();
    assert_eq!(
        RebaseRule::foreign_authors(&people, me.as_ref()),
        vec!["other@example.test", "teammate"]
    );
}
