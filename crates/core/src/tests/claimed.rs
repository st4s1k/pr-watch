use super::*;
use crate::store;
use std::path::Path;

fn conn() -> Connection {
    store::open(Path::new(":memory:")).expect("an in-memory db")
}

#[test]
fn a_subtask_names_its_storys_title_number() {
    let mut conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-018: Upload"}},
            {"key": "ORD-6", "parent": {"key": "ORD-1", "title": "No number here"}}], "family": []}"#;
    keep::serve_put(&mut conn, READ, read).expect("the read");
    assert_eq!(story_label(&conn, "ORD-5").as_deref(), Some("UPL-018"));
    assert_eq!(story_label(&conn, "ORD-6"), None);
    assert_eq!(story_label(&conn, "ORD-9"), None);
}

#[test]
fn a_subtask_is_held_by_its_storys_claim_and_nobody_else_is() {
    let mut conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::serve_put(&mut conn, READ, read).expect("the read");
    assert!(held(&conn, "ORD-5").is_none(), "no claim, no hold");
    keep::note_put(&mut conn, NOTE, "ORD-1", r#"{"by": "you", "at": "t"}"#).expect("claim");
    let line = held(&conn, "ORD-5").expect("the story's claim holds its subtask");
    assert!(line.starts_with("ORD-1 is claimed by you"), "{line}");
    assert!(held(&conn, "ORD-9").is_none(), "another ticket is free");
    assert!(
        held(&conn, "").is_none(),
        "a PR that names no ticket is free"
    );
}

#[test]
fn a_task_under_an_epic_is_its_own_story() {
    let mut conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}},
        {"key": "ORD-7", "subtask": false, "parent": {"key": "EP-1"}}], "family": []}"#;
    keep::serve_put(&mut conn, READ, read).expect("the read");
    assert_eq!(story_of(&conn, "ORD-5").as_deref(), Some("ORD-1"));
    assert_eq!(story_of(&conn, "ORD-7"), None);
    assert_eq!(crate::story::Story::of(&conn, "ORD-7").key, "ORD-7");
}
