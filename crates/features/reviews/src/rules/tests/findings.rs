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

#[test]
fn a_refused_finding_is_named_by_its_place_counted_from_one() {
    let untitled = Found {
        problem: "the helper leaks".into(),
        severity: "minor".into(),
        ..Found::default()
    };
    let err = FindingsRule::check_finding(&untitled, 2).unwrap_err();
    assert!(err.line.starts_with("finding 3:"), "{}", err.line);
}

#[test]
fn a_finding_needs_both_a_title_and_a_problem() {
    let no_problem = Found {
        title: "Leak".into(),
        severity: "minor".into(),
        ..Found::default()
    };
    assert!(FindingsRule::check_finding(&no_problem, 0).is_err());
}

#[test]
fn a_fix_must_close_the_problem_and_a_fallback_comes_beside_it_with_what_stays() {
    let found = |fix: &str, fallback: &str, stays: &str, closes: Option<bool>| Found {
        fix: fix.into(),
        fallback: fallback.into(),
        stays: stays.into(),
        closes,
        ..Found::default()
    };
    assert_eq!(
        FindingsRule::fix_problem(&found("close it", "", "", Some(false))),
        Some(NARROWS)
    );
    assert_eq!(
        FindingsRule::fix_problem(&found(" ", "narrow it", "the rest", None)),
        Some(ALONE)
    );
    assert_eq!(
        FindingsRule::fix_problem(&found("close it", "narrow it", " ", None)),
        Some(NO_STAYS)
    );
    assert_eq!(
        FindingsRule::fix_problem(&found("close it", "narrow it", "the rest", None)),
        None
    );
    assert_eq!(
        FindingsRule::fix_problem(&found("close it", "", "", None)),
        None
    );
}

#[test]
fn a_text_pass_takes_only_findings_with_a_place_in_the_text_and_no_file() {
    let text = |file: &str, area: &str| Found {
        file: file.into(),
        area: area.into(),
        ..valid_found()
    };
    assert!(FindingsRule::check_text_pass(&[text("", "the summary")]).is_ok());
    assert!(FindingsRule::check_text_pass(&[text("src/lib.rs", "the summary")]).is_err());
    assert!(FindingsRule::check_text_pass(&[text("", "")]).is_err());
}

#[test]
fn a_finding_found_again_while_still_open_keeps_its_id_and_gets_its_new_detail() {
    let snap = FindingsSnap {
        key: "orders#1".into(),
        state_word: "Fixing".into(),
        job: "review-1".into(),
        owner: "fix-1".into(),
        read: Read::Code,
        waits: false,
        rows: vec![FindingRowSnap {
            item: "orders-1-f1".into(),
            state: "open".into(),
            version: 1,
            detail_has_area: false,
            owners: vec!["orders#1".into()],
        }],
        found: vec![Found {
            earlier: "orders-1-f1".into(),
            ..valid_found()
        }],
    };
    let (dec, pass) = FindingsRule::decide_keep_all(&snap).unwrap();
    assert_eq!(pass.new, Vec::<String>::new());
    assert_eq!(pass.fixed, Vec::<String>::new());
    assert!(matches!(
        dec.changes.as_slice(),
        [Change::NoteText { kind: DETAIL, key, .. }] if key == "orders#1/orders-1-f1"
    ));
}

fn sweep(waits: bool, state: &str) -> (Decision<()>, LastPass) {
    FindingsRule::decide_keep_all(&FindingsSnap {
        key: "orders#1".into(),
        state_word: "Fixing".into(),
        job: "review-1".into(),
        owner: "fix-1".into(),
        read: Read::Code,
        waits,
        rows: vec![FindingRowSnap {
            item: "orders-1-f1".into(),
            state: state.into(),
            version: 3,
            detail_has_area: false,
            owners: vec!["orders#1".into()],
        }],
        found: Vec::new(),
    })
    .unwrap()
}

#[test]
fn a_finding_no_longer_found_is_read_once_pushed_and_not_found_once_fixed_unless_the_fix_waits() {
    let swept_event = |decision: &Decision<()>| match decision.changes.as_slice() {
        [Change::MoveSession(mv, _)] => Some(mv.event),
        [] => None,
        other => panic!("{other:?}"),
    };
    let (pushed, pass) = sweep(false, "pushed");
    assert_eq!(swept_event(&pushed), Some(ItemEvent::Read.word()));
    assert_eq!(pass.fixed, vec!["orders-1-f1"]);

    let (fixed, _) = sweep(false, "fixed_locally");
    assert_eq!(swept_event(&fixed), Some(ItemEvent::NotFound.word()));

    let (waiting, pass) = sweep(true, "fixed_locally");
    assert_eq!(swept_event(&waiting), None);
    assert_eq!(pass.fixed, Vec::<String>::new());
}

#[test]
fn an_unknown_mark_is_refused_naming_the_marks_there_are() {
    let refused = FindingsRule::decide_mark(&MarkSnap {
        key: "orders#1".into(),
        toast: "orders #1".into(),
        id: "f1".into(),
        mark: "finished".into(),
        why: String::new(),
        yours: true,
        has_detail: true,
        item_version: 1,
        item_owners: vec!["orders#1".into()],
        state_word: "In review".into(),
        kept_job: String::new(),
    })
    .unwrap_err();
    for mark in ["\"done\"", "\"not relevant\""] {
        assert!(refused.message.contains(mark), "{}", refused.message);
    }
}
