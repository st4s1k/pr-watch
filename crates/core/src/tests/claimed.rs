use super::*;
use crate::store;
use std::path::Path;

fn conn() -> Connection {
    store::open(Path::new(":memory:")).expect("an in-memory db")
}

#[test]
fn a_subtask_names_its_storys_title_number() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-018: Upload"}},
            {"key": "ORD-6", "parent": {"key": "ORD-1", "title": "No number here"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert_eq!(
        Claims(&conn).story_label("ORD-5").as_deref(),
        Some("UPL-018")
    );
    assert_eq!(Claims(&conn).story_label("ORD-6"), None);
    assert_eq!(Claims(&conn).story_label("ORD-9"), None);
}

#[test]
fn a_subtask_is_held_by_its_storys_claim_and_nobody_else_is() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert!(Claims(&conn).held("ORD-5").is_none(), "no claim, no hold");
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"by": "you", "at": "t"}"#)
        .expect("claim");
    let line = Claims(&conn)
        .held("ORD-5")
        .expect("the story's claim holds its subtask");
    assert!(line.starts_with("ORD-1 is claimed by you"), "{line}");
    assert!(
        Claims(&conn).held("ORD-9").is_none(),
        "another ticket is free"
    );
    assert!(
        Claims(&conn).held("").is_none(),
        "a PR that names no ticket is free"
    );
}

#[test]
fn a_task_under_an_epic_is_its_own_story() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}},
        {"key": "ORD-7", "subtask": false, "parent": {"key": "EP-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert_eq!(Claims(&conn).story_of("ORD-5").as_deref(), Some("ORD-1"));
    assert_eq!(Claims(&conn).story_of("ORD-7"), None);
    assert_eq!(crate::story::Story::of(&conn, "ORD-7").key, "ORD-7");
}

#[test]
fn a_claim_names_who_holds_it() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert_eq!(Claims(&conn).by("ORD-5"), None, "no claim, no name");
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"by": "ORD-034-orders", "at": "t"}"#)
        .expect("claim");
    assert_eq!(Claims(&conn).by("ORD-5").as_deref(), Some("ORD-034-orders"));
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"at": "t"}"#)
        .expect("claim");
    assert_eq!(Claims(&conn).by("ORD-5").as_deref(), Some("a terminal"));
}

#[test]
fn every_claim_is_listed_oldest_first() {
    let conn = conn();
    let keep = keep::Keep::on(&conn);
    keep.note_put(
        NOTE,
        "ABC-1",
        r#"{"by": "a", "at": "2026-11-19T14:02:00Z"}"#,
    )
    .expect("a claim");
    keep.note_put(
        NOTE,
        "ABC-2",
        r#"{"by": "b", "at": "2026-11-16T11:42:00Z"}"#,
    )
    .expect("a claim");
    let keys: Vec<String> = Claims(&conn)
        .all()
        .expect("claims")
        .into_iter()
        .map(|one| one.0)
        .collect();
    assert_eq!(keys, ["ABC-2", "ABC-1"]);
}
