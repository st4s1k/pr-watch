use prw_core::githost::Why;
use prw_core::table::Who;
use prw_store::decision::Change;

use super::*;

fn sha(s: &str) -> CommitSha {
    s.parse().unwrap()
}

fn candidate(ready: MergeReadiness, login_confirmed: bool) -> ReadAt<MergeSnap> {
    ReadAt::of(
        Some(sha("a000167")),
        1,
        MergeSnap {
            key: "orders#167".into(),
            repo_name: "orders".into(),
            is_merging: true,
            ready,
            login_confirmed,
        },
    )
    .unwrap()
}

#[test]
fn decide_blocks_outside_hours_wrong_login_over_repo_or_hold() {
    let ready = candidate(MergeReadiness::Ready, true);
    assert_eq!(MergeRule::decide(&ready, false, &[]).actions, Vec::new());
    assert_eq!(
        MergeRule::decide(&ready, true, &["orders".into()]).actions,
        Vec::new()
    );

    let wrong_login = candidate(MergeReadiness::Ready, false);
    assert_eq!(
        MergeRule::decide(&wrong_login, true, &[]).actions,
        Vec::new()
    );

    let held = candidate(MergeReadiness::Hold, true);
    assert!(matches!(
        MergeRule::decide(&held, true, &[]).actions[0],
        MergeAction::LogHold(_)
    ));

    assert_eq!(
        MergeRule::decide(&ready, true, &[]).actions,
        vec![MergeAction::MergeOnHost {
            head: sha("a000167")
        }]
    );
}

#[test]
fn decide_outcome_handles_done_refused_unsure_and_is_idempotent() {
    let read = ReadAt::of(
        Some(sha("a000167")),
        2,
        MergeOutcomeSnap {
            key: "orders#167".into(),
            job: "merge-orders#167-1".into(),
            is_merging: true,
        },
    )
    .unwrap();
    let done = MergeRule::decide_outcome(&read, &Wrote::Done(String::new()), None).unwrap();
    assert!(matches!(
        done.changes[0],
        Change::Clear { kind: REFUSED, .. }
    ));
    assert_eq!(
        done.actions,
        vec![MergeOutcomeAction::FoldNotesAndDone {
            job: "merge-orders#167-1".into()
        }]
    );

    let rerun_read = ReadAt::of(
        Some(sha("a000167")),
        3,
        MergeOutcomeSnap {
            key: "orders#167".into(),
            job: "merge-orders#167-1".into(),
            is_merging: false,
        },
    )
    .unwrap();
    let rerun = MergeRule::decide_outcome(&rerun_read, &Wrote::Done(String::new()), None).unwrap();
    assert_eq!(rerun.changes, Vec::new());
    assert_eq!(rerun.actions, Vec::new());

    let refused = MergeRule::decide_outcome(
        &read,
        &Wrote::Refused(Why("policy forbids".into())),
        Some(&Refusal {
            why: "old".into(),
            head: "a000167".into(),
            tries: 1,
        }),
    )
    .unwrap();
    assert!(matches!(
        refused.changes[0],
        Change::Note { kind: REFUSED, ref value, .. } if value["tries"] == 2
    ));

    let unsure = MergeRule::decide_outcome(&read, &Wrote::Unsure(Why("timeout".into())), None);
    assert!(unsure.is_err());
}

#[test]
fn decide_again_moves_merge_refused_to_merging_once() {
    let table = prw_pr::pr::table();
    let d1 = MergeRule::decide_again("o#1", Pr::MergeRefused, 4, &table);
    assert!(matches!(
        d1.changes[0],
        Change::Move(ref m) if m.by == Who::You && m.read == 4
    ));
    let d2 = MergeRule::decide_again("o#1", Pr::Merging, 5, &table);
    assert_eq!(d2.changes, Vec::new());
}
