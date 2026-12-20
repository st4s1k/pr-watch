use super::*;
use crate::keep;
use crate::store::{self, Db};
use serde_json::json;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;

struct CountingAlloc;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

fn conn() -> Db {
    store::open(Path::new(":memory:")).expect("an in-memory db")
}

fn tk(key: &str) -> TicketKey {
    key.parse().unwrap()
}

#[test]
fn a_subtask_names_its_storys_title_number() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-752: Upload"}},
            {"key": "ORD-6", "parent": {"key": "ORD-1", "title": "No number here"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert_eq!(
        Claims(&conn).story_label(&tk("ORD-5")).as_deref(),
        Some("UPL-752")
    );
    assert_eq!(Claims(&conn).story_label(&tk("ORD-6")), None);
    assert_eq!(Claims(&conn).story_label(&tk("ORD-9")), None);
}

#[test]
fn a_subtask_is_held_by_its_storys_claim_and_nobody_else_is() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert!(
        Claims(&conn).held(&tk("ORD-5")).is_none(),
        "no claim, no hold"
    );
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"by": "you", "at": "t"}"#)
        .expect("claim");
    let line = Claims(&conn)
        .held(&tk("ORD-5"))
        .expect("the story's claim holds its subtask");
    assert!(line.starts_with("ORD-1 is claimed by you"), "{line}");
    assert!(
        Claims(&conn).held(&tk("ORD-9")).is_none(),
        "another ticket is free"
    );
    assert!(
        "".parse::<TicketKey>().is_err(),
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
    assert_eq!(Claims(&conn).story_of(&tk("ORD-5")), Some(tk("ORD-1")));
    assert_eq!(Claims(&conn).story_of(&tk("ORD-7")), None);
    assert_eq!(
        crate::story::Story::of(&conn, &tk("ORD-7")).key,
        tk("ORD-7")
    );
}

#[test]
fn a_claim_names_who_holds_it() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    assert_eq!(Claims(&conn).by(&tk("ORD-5")), None, "no claim, no name");
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"by": "ORD-734-orders", "at": "t"}"#)
        .expect("claim");
    assert_eq!(
        Claims(&conn).by(&tk("ORD-5")).as_deref(),
        Some("ORD-734-orders")
    );
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"at": "t"}"#)
        .expect("claim");
    assert_eq!(
        Claims(&conn).by(&tk("ORD-5")).as_deref(),
        Some("a terminal")
    );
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
    let keys: Vec<TicketKey> = Claims(&conn)
        .all()
        .expect("claims")
        .into_iter()
        .map(|one| one.0)
        .collect();
    assert_eq!(keys, [tk("ABC-2"), tk("ABC-1")]);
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
    let rows: Vec<Value> = (1..=150)
        .map(|i| {
            let title = if i == 1 {
                first_title
            } else {
                "ORD-728: Orders"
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
    let read = big_read("ORD-728: Orders");
    Claims(&conn).keep_read(&read).expect("keep the read");

    let before = ALLOCS.get();
    let mut story = None;
    for _ in 0..20 {
        story = Claims(&conn).story_of(&tk("ORD-300"));
    }
    let label = Claims(&conn).story_label(&tk("ORD-300"));
    let used = ALLOCS.get() - before;

    assert_eq!(story, Some(tk("ORD-299")));
    assert_eq!(label.as_deref(), Some("ORD-728"));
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
        story = Claims(&conn).story_of(&tk("ORD-2"));
    }
    let label = Claims(&conn).story_label(&tk("ORD-2"));
    let used = ALLOCS.get() - before;

    assert_eq!(label.as_deref(), Some("A\"B"));
    assert_eq!(story, Some(tk("ORD-1")));
    assert!(
        used <= LOOKUP_ALLOC_BOUND,
        "expected escaped label to stay on the index (at most {LOOKUP_ALLOC_BOUND} allocations), used {used}"
    );
}

#[test]
fn a_missing_stories_index_is_built_on_first_read() {
    let conn = conn();
    let read = big_read("ORD-728: Orders");
    keep::Keep::on(&conn)
        .serve_put(READ, &read.to_string())
        .expect("keep tickets-read without index");

    assert_eq!(Claims(&conn).story_of(&tk("ORD-300")), Some(tk("ORD-299")));

    let before = ALLOCS.get();
    let mut story = None;
    for _ in 0..20 {
        story = Claims(&conn).story_of(&tk("ORD-300"));
    }
    let label = Claims(&conn).story_label(&tk("ORD-300"));
    let used = ALLOCS.get() - before;

    assert_eq!(story, Some(tk("ORD-299")));
    assert_eq!(label.as_deref(), Some("ORD-728"));
    assert!(
        used <= LOOKUP_ALLOC_BOUND,
        "expected first read to backfill tickets-stories (at most {LOOKUP_ALLOC_BOUND} allocations), used {used}"
    );
}

#[test]
fn the_stories_of_a_whole_read_come_in_one_look_and_match_each_single_look() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}},
        {"key": "ORD-6", "subtask": true, "parent": {"key": "ORD-1"}},
        {"key": "ORD-7", "subtask": false, "parent": {"key": "EP-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    let stories = Claims(&conn).stories();
    assert_eq!(stories.len(), 2);
    for key in ["ORD-5", "ORD-6", "ORD-7"] {
        assert_eq!(
            stories.get(key).cloned(),
            Claims(&conn).story_of(&tk(key)),
            "{key}"
        );
    }
    keep::Keep::on(&conn)
        .serve_put(STORIES, r#"[["ORD-9", "ORD-2", null]]"#)
        .expect("the index");
    assert_eq!(
        Claims(&conn).stories().get("ORD-9").cloned(),
        Some(tk("ORD-2"))
    );
}

#[test]
fn a_kept_read_is_parsed_once_per_version_and_isolated_per_db() {
    let first_db = conn();
    let second_db = conn();
    let first = json!({"rows": [{"key": "ORD-1"}], "family": []});
    let second = json!({"rows": [{"key": "ORD-2"}], "family": []});

    Claims(&first_db).keep_read(&first).expect("keep first");
    Claims(&second_db).keep_read(&second).expect("keep second");

    reset_read_parses();
    let a = Claims(&first_db).read().expect("first read");
    let b = Claims(&first_db).read().expect("cached first read");
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(a["rows"][0]["key"], "ORD-1");
    assert_eq!(read_parses(), 1);

    let other = Claims(&second_db).read().expect("second db read");
    assert_eq!(other["rows"][0]["key"], "ORD-2");
    assert_eq!(read_parses(), 2);

    let updated = json!({"rows": [{"key": "ORD-3"}], "family": []});
    Claims(&first_db).keep_read(&updated).expect("keep updated");
    let c = Claims(&first_db).read().expect("updated read");
    assert_eq!(c["rows"][0]["key"], "ORD-3");
    assert_eq!(read_parses(), 3);

    let unversioned = conn();
    keep::Keep::on(&unversioned)
        .serve_put(READ, &first.to_string())
        .expect("raw write");
    reset_read_parses();
    let u1 = Claims(&unversioned).read().expect("unversioned 1");
    let u2 = Claims(&unversioned).read().expect("unversioned 2");
    assert!(!Arc::ptr_eq(&u1, &u2));
    assert_eq!(u1["rows"][0]["key"], "ORD-1");
    assert_eq!(read_parses(), 2);
}
