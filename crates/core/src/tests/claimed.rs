use super::*;
use crate::store;
use serde_json::json;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;

struct CountingAlloc;

thread_local! {
    /// The allocations of this thread alone: another test's thread never adds to a test's count.
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
        System.realloc(ptr, layout, new_size)
    }
}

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

fn deep_doc() -> Value {
    let paragraphs: Vec<Value> = (0..32)
        .map(|i| {
            json!({
                "type": "paragraph",
                "content": [
                    {"type": "text", "text": format!("Line {i}: ticket details with nested nodes.")},
                    {"type": "bulletList", "content": [
                        {"type": "listItem", "content": [
                            {"type": "paragraph", "content": [
                                {"type": "text", "text": "Nested item text for the description document."}
                            ]}
                        ]}
                    ]}
                ]
            })
        })
        .collect();
    json!({"type": "doc", "version": 1, "content": paragraphs})
}

const LOOKUP_ALLOC_BOUND: usize = 420;

fn big_read(first_title: &str) -> Value {
    let doc = deep_doc();
    // every row a subtask of its own story, so the index holds 150 places, not one
    let rows: Vec<Value> = (1..=150)
        .map(|i| {
            let title = if i == 1 {
                first_title
            } else {
                "ORD-028: Orders"
            };
            json!({
                "key": format!("ORD-{}", i * 2),
                "subtask": true,
                "parent": {"key": format!("ORD-{}", i * 2 - 1), "title": title},
                "descriptionDoc": doc,
            })
        })
        .collect();
    json!({"rows": rows, "family": []})
}

#[test]
fn a_story_read_allocates_little_however_big_the_tickets_read() {
    let conn = conn();
    let read = big_read("ORD-028: Orders");
    Claims(&conn).keep_read(&read).expect("keep the read");

    let before = ALLOCS.get();
    let mut story = None;
    for _ in 0..20 {
        story = Claims(&conn).story_of("ORD-300");
    }
    let label = Claims(&conn).story_label("ORD-300");
    let used = ALLOCS.get() - before;

    assert_eq!(story.as_deref(), Some("ORD-299"));
    assert_eq!(label.as_deref(), Some("ORD-028"));
    assert!(
        used <= LOOKUP_ALLOC_BOUND,
        "expected at most {LOOKUP_ALLOC_BOUND} allocations for 20 story_of + 1 story_label calls, used {used}"
    );
}

#[test]
fn a_title_number_the_index_must_escape_is_still_read() {
    let conn = conn();
    let read = big_read("A\"B: Orders");
    Claims(&conn).keep_read(&read).expect("keep the read");

    let before = ALLOCS.get();
    let mut story = None;
    for _ in 0..20 {
        story = Claims(&conn).story_of("ORD-2");
    }
    let label = Claims(&conn).story_label("ORD-2");
    let used = ALLOCS.get() - before;

    assert_eq!(label.as_deref(), Some("A\"B"));
    assert_eq!(story.as_deref(), Some("ORD-1"));
    assert!(
        used <= LOOKUP_ALLOC_BOUND,
        "expected escaped label to stay on the index (at most {LOOKUP_ALLOC_BOUND} allocations), used {used}"
    );
}

#[test]
fn a_missing_stories_index_is_built_on_first_read() {
    let conn = conn();
    let read = big_read("ORD-028: Orders");
    // Simulate a database from before the index shipped: tickets-read exists, tickets-stories does not.
    keep::Keep::on(&conn)
        .serve_put(READ, &read.to_string())
        .expect("keep tickets-read without index");

    assert_eq!(
        Claims(&conn).story_of("ORD-300").as_deref(),
        Some("ORD-299")
    );

    let before = ALLOCS.get();
    let mut story = None;
    for _ in 0..20 {
        story = Claims(&conn).story_of("ORD-300");
    }
    let label = Claims(&conn).story_label("ORD-300");
    let used = ALLOCS.get() - before;

    assert_eq!(story.as_deref(), Some("ORD-299"));
    assert_eq!(label.as_deref(), Some("ORD-028"));
    assert!(
        used <= LOOKUP_ALLOC_BOUND,
        "expected first read to backfill tickets-stories (at most {LOOKUP_ALLOC_BOUND} allocations), used {used}"
    );
}
