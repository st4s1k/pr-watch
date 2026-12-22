use prw_core::state::table_of;
use prw_pr::pr::Pr;
use prw_store::decision::Change;

use super::*;

fn snap() -> HandChangeSnap {
    HandChangeSnap {
        key: "orders#167".into(),
        shown: "orders #167".into(),
        pr_open: true,
        pr_state: Pr::ChecksRunning,
        pr_version: 3,
        pr_state_word: "Checks running".into(),
        moved_to: Some(Pr::Fixing),
        existing_changes: 1,
        open_findings: vec!["f1".into()],
        what: "rename the helper".into(),
        why: Some("clearer   name".into()),
        finding: Some("f1".into()),
        by: "user".into(),
        now: 1_700_000_000,
    }
}

#[test]
fn decide_change_validates_pr_and_finding_and_builds_moves_and_notes() {
    let table = table_of::<Pr>();
    let (decision, line) = HandRule::decide_change(&snap(), &table).unwrap();
    assert_eq!(line, "orders#167: h2 handed to the fix session · with f1\n");
    assert_eq!(decision.changes.len(), 6);
    assert!(matches!(decision.changes[0], Change::PutItem { .. }));
    assert!(matches!(decision.changes[1], Change::Move(_)));
    assert!(matches!(
        decision.actions.as_slice(),
        [
            HandAction::ReplaceOlder { .. },
            HandAction::Lend,
            HandAction::NotifySession { .. }
        ]
    ));

    let missing_finding = HandChangeSnap {
        finding: Some("f9".into()),
        ..snap()
    };
    let err = HandRule::decide_change(&missing_finding, &table).unwrap_err();
    assert!(err.line.contains("no open finding f9"), "{}", err.line);

    let closed = HandChangeSnap {
        pr_open: false,
        ..snap()
    };
    assert!(HandRule::decide_change(&closed, &table).is_err());
}

#[test]
fn the_fix_session_is_told_the_change_its_id_finding_and_why() {
    let table = table_of::<Pr>();
    let notify = |snap: &HandChangeSnap| {
        let (decision, _) = HandRule::decide_change(snap, &table).unwrap();
        let Some(HandAction::NotifySession { text, .. }) = decision.actions.last().cloned() else {
            panic!("{:?}", decision.actions);
        };
        text
    };
    let told = notify(&snap());
    for part in [
        "orders#167",
        "h2 with f1 (clearer name)",
        "rename the helper",
        "settled <repo> <pr> h2 fixed",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }

    let blank_why = HandChangeSnap {
        why: Some("   ".into()),
        finding: None,
        ..snap()
    };
    let told = notify(&blank_why);
    assert!(told.contains("h2: rename the helper"), "{told}");
}
