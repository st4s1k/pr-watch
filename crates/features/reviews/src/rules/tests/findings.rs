use prw_pr::items::DETAIL;
use prw_store::decision::Change;

use super::*;

fn valid_found() -> Found {
    Found {
        file: "src/lib.rs".into(),
        line: 10,
        title: "Missing check".into(),
        problem: "Panics on empty input".into(),
        severity: "minor".into(),
        ..Found::default()
    }
}

#[test]
fn keep_all_creates_notes_and_sweeps_fixed() {
    let snap = FindingsSnap {
        key: "orders#1".into(),
        state_word: "Fixing".into(),
        job: "review-1".into(),
        owner: "fix-1".into(),
        read: Read::Code,
        waits: false,
        rows: vec![
            FindingRowSnap {
                item: "orders-1-f1".into(),
                state: "done".into(),
                version: 2,
                detail_has_area: false,
                owners: vec!["orders#1".into()],
            },
            FindingRowSnap {
                item: "orders-1-f2".into(),
                state: "open".into(),
                version: 1,
                detail_has_area: false,
                owners: vec!["orders#1".into()],
            },
        ],
        found: vec![
            Found {
                earlier: "orders-1-f1".into(),
                ..valid_found()
            },
            valid_found(),
        ],
    };
    let (dec, pass) = FindingsRule::decide_keep_all(&snap).unwrap();
    assert_eq!(pass.new, vec!["orders-1-f3"]);
    assert_eq!(pass.fixed, vec!["orders-1-f2"]);
    assert_eq!(dec.actions, Vec::new());
    assert!(matches!(
        &dec.changes[0],
        Change::PutItem { pr, item, kind: "finding" } if pr == "orders#1" && item == "orders-1-f3"
    ));
    assert!(matches!(
        &dec.changes[1],
        Change::MoveSession(mv, actor) if mv.event == "found" && mv.read == 0 && actor == "review-1"
    ));
    assert!(matches!(
        dec.changes[2],
        Change::NoteText { kind: DETAIL, .. }
    ));
    assert!(matches!(
        &dec.changes[3],
        Change::MoveSession(mv, actor) if mv.event == "not_found" && actor == "review-1"
    ));

    let text_err = FindingsRule::decide_keep_all(&FindingsSnap {
        read: Read::Text,
        ..snap
    });
    assert!(text_err.is_err());
}

#[test]
fn mark_validates_target_and_builds_move_decision() {
    let bad = FindingsRule::decide_mark(&MarkSnap {
        key: "orders#1".into(),
        toast: "orders #1".into(),
        id: "f1".into(),
        mark: "unknown".into(),
        why: String::new(),
        yours: true,
        has_detail: true,
        item_version: 1,
        item_owners: vec!["orders#1".into()],
        state_word: "In review".into(),
        kept_job: String::new(),
    })
    .unwrap_err();
    assert!(!bad.ok);

    let ok = FindingsRule::decide_mark(&MarkSnap {
        key: "orders#1".into(),
        toast: "orders #1".into(),
        id: "f1".into(),
        mark: "pick:review".into(),
        why: String::new(),
        yours: true,
        has_detail: true,
        item_version: 2,
        item_owners: vec!["orders#1".into()],
        state_word: "In review".into(),
        kept_job: String::new(),
    })
    .unwrap();
    assert_eq!(ok.changes.len(), 2);
}
