use super::*;
use crate::store;
use std::path::Path;

fn story() -> Story {
    Story::named("KIT-1".parse().unwrap())
}

fn said(text: &str) -> Decision<'_> {
    Decision {
        text,
        link: "",
        question: None,
        settles: None,
    }
}

#[test]
fn a_decision_is_read_and_written_under_one_lock() {
    let mut db = store::open(Path::new(":memory:")).unwrap();
    let start = db.read_locks();
    keep::Keep::on(&db).note_put("plain", "one", "v").unwrap();
    let bare = db.read_locks() - start;

    let start = db.read_locks();
    story().decide(&mut db, &said("Use blue"), 100).unwrap();

    assert_eq!(db.read_locks() - start, bare);
}

#[test]
fn two_decisions_are_both_kept_in_order() {
    let mut db = store::open(Path::new(":memory:")).unwrap();

    story().decide(&mut db, &said("Use blue"), 100).unwrap();
    story().decide(&mut db, &said("Use red"), 200).unwrap();

    let kept: Vec<(String, String)> = story()
        .decisions(&db)
        .iter()
        .map(|one| {
            (
                one["id"].as_str().unwrap().into(),
                one["text"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        kept,
        [
            ("d1".into(), "Use blue".into()),
            ("d2".into(), "Use red".into())
        ]
    );
}

#[test]
fn a_decision_starts_a_new_list_over_a_note_that_is_not_json() {
    let mut db = store::open(Path::new(":memory:")).unwrap();
    keep::Keep::on(&db)
        .note_put(DECISIONS, "KIT-1", "not json")
        .unwrap();

    story().decide(&mut db, &said("Use blue"), 100).unwrap();

    let kept = story().decisions(&db);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["id"], "d1");
}

#[test]
fn a_decision_whose_note_cannot_be_read_writes_nothing() {
    let mut db = store::open(Path::new(":memory:")).unwrap();
    story().decide(&mut db, &said("Use blue"), 100).unwrap();
    db.write(|tx| tx.exec("UPDATE serve SET value = CAST(value AS BLOB)", []))
        .unwrap();

    let failed = story().decide(&mut db, &said("Use red"), 200);

    db.write(|tx| tx.exec("UPDATE serve SET value = CAST(value AS TEXT)", []))
        .unwrap();
    assert!(failed.is_err());
    let kept = story().decisions(&db);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["text"], "Use blue");
}
