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
            ready,
            login_confirmed,
        },
    )
    .unwrap()
}

#[test]
fn decide_blocks_wrong_login_logs_hold_and_merges_ready() {
    let ready = candidate(MergeReadiness::Ready, true);

    let wrong_login = candidate(MergeReadiness::Ready, false);
    assert_eq!(MergeRule::decide(&wrong_login).actions, Vec::new());

    let held = candidate(MergeReadiness::Hold, true);
    assert!(matches!(
        MergeRule::decide(&held).actions[0],
        MergeAction::LogHold(_)
    ));

    let cut = candidate(MergeReadiness::NotReadWhole, true);
    assert_eq!(
        MergeRule::decide(&cut).actions,
        vec![MergeAction::LogHold(
            "orders#167: not merged at this check: it was not read whole".into()
        )]
    );

    assert_eq!(
        MergeRule::decide(&ready).actions,
        vec![MergeAction::MergeOnHost {
            head: sha("a000167")
        }]
    );
}

#[test]
fn decide_outcome_handles_done_refused_and_unsure() {
    let read = ReadAt::of(
        Some(sha("a000167")),
        2,
        MergeOutcomeSnap {
            key: "orders#167".into(),
            job: "merge-orders#167-1".into(),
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
