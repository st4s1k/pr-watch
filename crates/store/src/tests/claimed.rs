#![allow(unsafe_code)]
use super::*;
use crate::keep;
use crate::store::{self, Db};
use prw_types::fresh_dir;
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
fn a_story_whose_claim_is_not_json_holds_its_subtask() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", "{")
        .expect("a damaged claim");

    let line = Claims(&conn)
        .held(&tk("ORD-5"))
        .expect("a claim that cannot be read holds");

    assert!(
        line.starts_with("ORD-1's claim could not be read"),
        "{line}"
    );
    assert!(line.ends_with("PR Watch's session stops here"), "{line}");
    assert_eq!(Claims::held_in(&conn, &tk("ORD-5")), Some(line));
    let held = Claims(&conn).holder(&tk("ORD-5")).expect("it is held");
    assert_eq!(held.key, tk("ORD-1"));
    assert!(held.claim.is_err(), "{held:?}");
    assert_eq!(Claims(&conn).by(&tk("ORD-5")).as_deref(), Some("someone"));
    assert_eq!(
        Claims(&conn).held(&tk("ORD-9")),
        None,
        "another ticket is free"
    );
}

#[test]
fn a_tickets_holder_is_its_own_claim_or_its_storys_with_the_key_it_is_on() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    let claim_on = |key: &str, by: &str| {
        let holder = prw_types::claim::Holder::Session(by.into());
        let claim = Claim {
            holder,
            at: "t".into(),
        };
        keep::Keep::on(&conn)
            .note_put(NOTE, key, &claim.note().to_string())
            .expect("claim");
        Some(Held {
            key: tk(key),
            claim: Ok(claim),
        })
    };
    let holder = || Claims(&conn).holder(&tk("ORD-5"));
    assert_eq!(holder(), None, "nobody claimed it");

    let storys = claim_on("ORD-1", "ORD-734-orders");
    assert_eq!(holder(), storys, "the story's claim holds its subtask");

    let own = claim_on("ORD-5", "ORD-735-lines");
    assert_eq!(holder(), own, "its own claim comes before the story's");

    keep::Keep::on(&conn)
        .note_del(NOTE, "ORD-5")
        .expect("given back");
    assert_eq!(holder(), storys, "its own claim is gone");

    keep::Keep::on(&conn)
        .note_del(NOTE, "ORD-1")
        .expect("given back");
    assert_eq!(holder(), None, "both claims are gone");
}

#[test]
fn a_ticket_is_held_while_the_read_of_its_claim_fails() {
    let (dir, conn) = file_db("claim-read-fails");
    let path = dir.join("pr-watch.db");
    keep::Keep::on(&conn)
        .note_put(NOTE, "ORD-1", r#"{"by": "you", "at": "t"}"#)
        .expect("claim");

    crate::testhelp::TestDb::rename_table(&path, "serve", "serve_gone").expect("break the notes");
    let broken = Claims(&conn).held(&tk("ORD-1"));
    crate::testhelp::TestDb::rename_table(&path, "serve_gone", "serve").expect("mend the notes");

    let broken = broken.expect("a claim that cannot be read holds");
    assert!(
        broken.starts_with("ORD-1's claim could not be read"),
        "{broken}"
    );
    assert!(broken.contains("no such table"), "the reason: {broken}");
    assert_eq!(
        Claims(&conn).held(&tk("ORD-1")).as_deref(),
        Some("ORD-1 is claimed by you since t: PR Watch's session stops here")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_ticket_with_no_claim_note_is_free() {
    let conn = conn();
    assert_eq!(Claims(&conn).held(&tk("ORD-1")), None);
    assert_eq!(Claims::held_in(&conn, &tk("ORD-1")), None);
    assert_eq!(Claims(&conn).holder(&tk("ORD-1")), None);
    assert_eq!(Claims(&conn).by(&tk("ORD-1")), None);
}

#[test]
fn a_note_tells_no_claim_a_claim_and_one_that_cannot_be_read_apart() {
    let (dir, conn) = file_db("note-kinds");
    let path = dir.join("pr-watch.db");
    let key = tk("ORD-1");
    let put = |text| {
        keep::Keep::on(&conn)
            .note_put(NOTE, "ORD-1", text)
            .expect("a note");
    };
    assert_eq!(Claims(&conn).note(&key), Ok(None));

    let good = r#"{"by": "ORD-734-orders", "who": "session", "at": "t"}"#;
    put(good);
    let claim = Claim {
        holder: prw_types::claim::Holder::Session("ORD-734-orders".into()),
        at: "t".into(),
    };
    assert_eq!(
        Claims(&conn).note(&key),
        Ok(Some(Note {
            text: good.into(),
            claim: Some(claim),
        }))
    );

    put("{");
    assert_eq!(
        Claims(&conn).note(&key),
        Ok(Some(Note {
            text: "{".into(),
            claim: None,
        }))
    );

    crate::testhelp::TestDb::rename_table(&path, "serve", "serve_gone").expect("break the notes");
    let unread = Claims(&conn).note(&key).expect_err("no table to read");
    assert!(unread.line.contains("no such table"), "{unread}");
    let _ = std::fs::remove_dir_all(&dir);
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
fn story_place_tells_story_own_and_unknown_apart() {
    let conn = conn();
    assert_eq!(
        Claims(&conn).story_place(&tk("API-45")),
        Ok(StoryPlace::Own)
    );

    let read = r#"{"rows": [
        {"key": "API-45", "subtask": true, "parent": {"key": "API-40"}},
        {"key": "API-46", "subtask": true},
        {"key": "API-40", "subtask": false}
    ], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");

    assert_eq!(
        Claims(&conn).story_place(&tk("API-45")),
        Ok(StoryPlace::Story(tk("API-40")))
    );
    assert_eq!(
        Claims(&conn).story_place(&tk("API-46")),
        Ok(StoryPlace::Unknown)
    );
    assert_eq!(
        Claims(&conn).story_place(&tk("API-40")),
        Ok(StoryPlace::Own)
    );
    assert_eq!(
        Claims(&conn).story_place(&tk("API-99")),
        Ok(StoryPlace::Unknown)
    );
}

#[test]
fn story_place_returns_error_when_the_read_cannot_be_read() {
    let (dir, conn) = file_db("story-place-read-fails");
    let path = dir.join("pr-watch.db");
    crate::testhelp::TestDb::rename_table(&path, "serve", "serve_gone").expect("break serve");
    let err = Claims(&conn)
        .story_place(&tk("API-45"))
        .expect_err("no table to read");
    assert!(err.line.contains("no such table"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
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
fn every_claim_is_listed_oldest_first_after_the_ones_that_cannot_be_read() {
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
    keep.note_put(NOTE, "ABC-3", "not json")
        .expect("a damaged claim");
    let notes = Claims(&conn).all().expect("claims");
    let listed: Vec<(&str, Option<&str>)> = notes
        .iter()
        .map(|(key, note)| {
            (
                key.as_str(),
                note.claim.as_ref().map(|claim| claim.at.as_str()),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("ABC-3", None),
            ("ABC-2", Some("2026-11-16T11:42:00Z")),
            ("ABC-1", Some("2026-11-19T14:02:00Z")),
        ]
    );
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
    Claims(&conn)
        .keep_read(Arc::new(read))
        .expect("keep the read");
    Claims(&conn).story_of(&tk("ORD-300"));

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
fn the_stories_of_a_whole_read_come_in_one_look_and_match_each_single_look() {
    let conn = conn();
    let read = r#"{"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}},
        {"key": "ORD-6", "subtask": true, "parent": {"key": "ORD-1"}},
        {"key": "ORD-7", "subtask": false, "parent": {"key": "EP-1"}}], "family": []}"#;
    keep::Keep::on(&conn)
        .serve_put(READ, read)
        .expect("the read");
    let stories = Claims(&conn).stories().expect("the stories");
    assert_eq!(stories.len(), 2);
    for key in ["ORD-5", "ORD-6", "ORD-7"] {
        assert_eq!(
            stories.get(key).cloned(),
            Claims(&conn).story_of(&tk(key)),
            "{key}"
        );
    }
}

#[test]
fn a_kept_read_is_parsed_once_per_version_and_isolated_per_db() {
    let first_db = conn();
    let second_db = conn();
    let first = json!({"rows": [{"key": "ORD-1"}], "family": []});
    let second = json!({"rows": [{"key": "ORD-2"}], "family": []});

    Claims(&first_db)
        .keep_read(Arc::new(first.clone()))
        .expect("keep first");
    Claims(&second_db)
        .keep_read(Arc::new(second))
        .expect("keep second");
    forget_kept_reads();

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
    Claims(&first_db)
        .keep_read(Arc::new(updated))
        .expect("keep updated");
    let c = Claims(&first_db).read().expect("updated read");
    assert_eq!(c["rows"][0]["key"], "ORD-3");
    assert_eq!(read_parses(), 2);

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

fn one_story(story: &str, label: &str) -> Value {
    json!({"rows": [{"key": "ORD-2", "subtask": true,
        "parent": {"key": story, "title": format!("{label}: Orders")}}], "family": []})
}

#[test]
fn many_lookups_after_one_kept_read_build_the_story_map_once() {
    let conn = conn();
    reset_story_maps();
    Claims(&conn)
        .keep_read(Arc::new(one_story("ORD-1", "ORD-728")))
        .expect("keep the read");
    for _ in 0..20 {
        assert_eq!(Claims(&conn).story_of(&tk("ORD-2")), Some(tk("ORD-1")));
        assert_eq!(
            Claims(&conn).story_label(&tk("ORD-2")).as_deref(),
            Some("ORD-728")
        );
        assert_eq!(Claims(&conn).holder(&tk("ORD-2")), None);
    }
    assert_eq!(story_maps(), 1);
}

#[test]
fn a_new_kept_read_rebuilds_the_story_map_for_the_next_lookup() {
    let conn = conn();
    Claims(&conn)
        .keep_read(Arc::new(one_story("ORD-1", "ORD-728")))
        .expect("first");
    assert_eq!(Claims(&conn).story_of(&tk("ORD-2")), Some(tk("ORD-1")));
    reset_story_maps();
    Claims(&conn)
        .keep_read(Arc::new(one_story("ORD-9", "ORD-800")))
        .expect("second");
    assert_eq!(Claims(&conn).story_of(&tk("ORD-2")), Some(tk("ORD-9")));
    assert_eq!(
        Claims(&conn).story_label(&tk("ORD-2")).as_deref(),
        Some("ORD-800")
    );
    assert_eq!(story_maps(), 1);
}

#[test]
fn two_dbs_keep_their_own_story_maps() {
    let first = conn();
    let second = conn();
    reset_story_maps();
    Claims(&first)
        .keep_read(Arc::new(one_story("ORD-1", "ORD-728")))
        .expect("first");
    Claims(&second)
        .keep_read(Arc::new(one_story("ORD-7", "ORD-900")))
        .expect("second");
    for _ in 0..3 {
        assert_eq!(Claims(&first).story_of(&tk("ORD-2")), Some(tk("ORD-1")));
        assert_eq!(Claims(&second).story_of(&tk("ORD-2")), Some(tk("ORD-7")));
    }
    assert_eq!(story_maps(), 2);
}

#[test]
fn lookups_inside_a_read_share_the_story_map_too() {
    let conn = conn();
    reset_story_maps();
    Claims(&conn)
        .keep_read(Arc::new(one_story("ORD-1", "ORD-728")))
        .expect("keep the read");
    conn.read(|rx| {
        for _ in 0..5 {
            assert_eq!(Claims::story_of_in(rx, &tk("ORD-2")), Some(tk("ORD-1")));
        }
        Ok::<_, Failure>(())
    })
    .expect("read");
    assert_eq!(Claims(&conn).story_of(&tk("ORD-2")), Some(tk("ORD-1")));
    assert_eq!(story_maps(), 1);
}

fn stored_text(conn: &Db) -> String {
    keep::Keep::on(conn)
        .serve_get(READ)
        .expect("the stored read")
        .expect("a stored read")
}

fn file_db(name: &str) -> (std::path::PathBuf, Db) {
    let dir = fresh_dir(&format!("prw-claimed-{name}"));
    let db = store::open(&dir.join("pr-watch.db")).expect("a file db");
    (dir, db)
}

#[test]
fn a_read_kept_by_this_process_is_not_parsed_again() {
    let conn = conn();
    let read = one_story("ORD-1", "ORD-728");
    Claims(&conn)
        .keep_read(Arc::new(read.clone()))
        .expect("keep the read");
    reset_read_parses();

    let served = Claims(&conn).read().expect("the kept read");
    let stories = Claims(&conn).stories().expect("the stories");

    assert_eq!(*served, read);
    assert_eq!(stories.get("ORD-2"), Some(&tk("ORD-1")));
    assert_eq!(read_parses(), 0);
}

#[test]
fn the_kept_value_equals_its_text() {
    let conn = conn();
    let read = json!({
        "at": "2026-12-21T10:00:00Z",
        "rows": [{
            "key": "ORD-2",
            "points": 0.5,
            "estimate": 18_446_744_073_709_551_615u64,
            "offset": -9_223_372_036_854_775_808i64,
            "title": "Bestellübersicht für Ünïcödé, 注文 🚚, \"quoted\"\n\ttabbed",
            "labels": [],
            "descriptionDoc": deep_doc(),
            "parent": {"key": "ORD-1", "title": "ORD-728: Orders", "fields": {}},
        }],
        "family": [],
    });
    Claims(&conn)
        .keep_read(Arc::new(read.clone()))
        .expect("keep the read");

    let served = Claims(&conn).read().expect("the kept read");
    let parsed: Value = serde_json::from_str(&stored_text(&conn)).expect("the text parses");

    assert_eq!(*served, parsed);
    assert_eq!(*served, read);
}

#[test]
fn a_long_float_is_served_as_its_text_parses() {
    let conn = conn();
    let read = json!({"rows": [{"key": "ORD-2", "points": 1.0715660391465826e-75}], "family": []});
    Claims(&conn)
        .keep_read(Arc::new(read))
        .expect("keep the read");

    let served = Claims(&conn).read().expect("the kept read");
    let parsed: Value = serde_json::from_str(&stored_text(&conn)).expect("the text parses");

    assert_eq!(*served, parsed);
}

#[test]
fn a_rolled_back_keep_is_not_served() {
    let conn = conn();
    let before = one_story("ORD-1", "ORD-728");
    let after = one_story("ORD-9", "ORD-800");
    Claims(&conn)
        .keep_read(Arc::new(before.clone()))
        .expect("keep the first read");
    assert_eq!(Claims(&conn).story_of(&tk("ORD-2")), Some(tk("ORD-1")));

    let failed: Result<(), Failure> = conn.write(|_| {
        Claims(&conn).keep_read(Arc::new(after))?;
        Err(prw_types::failure::refused("the round stops"))
    });

    assert!(failed.is_err());
    assert_eq!(*Claims(&conn).read().expect("the read before"), before);
    assert_eq!(Claims(&conn).story_of(&tk("ORD-2")), Some(tk("ORD-1")));
}

#[test]
fn another_connection_parses_a_new_version_once() {
    let (dir, writer) = file_db("other-connection");
    let reader = store::open(&dir.join("pr-watch.db")).expect("a second db on the file");
    let read = one_story("ORD-1", "ORD-728");
    Claims(&writer)
        .keep_read(Arc::new(read.clone()))
        .expect("keep the read");
    forget_kept_reads();
    reset_read_parses();

    let first = Claims(&reader).read().expect("the first read");
    let second = Claims(&reader).read().expect("the second read");
    let story = Claims(&reader).story_of(&tk("ORD-2"));

    assert_eq!(*first, read);
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(story, Some(tk("ORD-1")));
    assert_eq!(read_parses(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

fn headed(mut read: Value, head: Value) -> Value {
    let Value::Object(fields) = head else {
        panic!("a head object");
    };
    for (name, value) in fields {
        read[name] = value;
    }
    read
}

fn top_fields(read: &Value) -> Vec<String> {
    let mut names: Vec<String> = read
        .as_object()
        .expect("a read object")
        .keys()
        .cloned()
        .collect();
    names.sort();
    names
}

#[test]
fn a_read_with_the_same_tickets_rewrites_only_its_head() {
    let conn = conn();
    Claims(&conn)
        .keep_read(Arc::new(headed(big_read("one"), json!({"at": "T1"}))))
        .expect("the first keep");
    let first_text = stored_text(&conn);

    let second = headed(big_read("one"), json!({"at": "T2"}));
    Claims(&conn)
        .keep_read(Arc::new(second.clone()))
        .expect("the second keep");

    assert_eq!(stored_text(&conn), first_text);
    let served = Claims(&conn).read().expect("the kept read");
    assert_eq!(served["at"], "T2");
    assert_eq!(served["rows"], second["rows"]);
    assert_eq!(served["family"], second["family"]);
}

#[test]
fn another_process_reads_the_new_head_with_the_old_body() {
    let (dir, writer) = file_db("new-head");
    let reader = store::open(&dir.join("pr-watch.db")).expect("a second db on the file");
    Claims(&writer)
        .keep_read(Arc::new(headed(big_read("one"), json!({"at": "T1"}))))
        .expect("the first keep");
    let second = headed(big_read("one"), json!({"at": "T2"}));
    Claims(&writer)
        .keep_read(Arc::new(second.clone()))
        .expect("the second keep");
    forget_kept_reads();
    reset_read_parses();

    let served = Claims(&reader)
        .read()
        .expect("the read of the other process");

    assert_eq!(served["at"], "T2");
    assert_eq!(served["rows"], second["rows"]);
    assert_eq!(served["family"], second["family"]);
    assert_eq!(read_parses(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_changed_ticket_rewrites_the_body() {
    let conn = conn();
    Claims(&conn)
        .keep_read(Arc::new(headed(big_read("one"), json!({"at": "T1"}))))
        .expect("the first keep");
    Claims(&conn)
        .keep_read(Arc::new(headed(
            big_read("ORD-900: Renamed"),
            json!({"at": "T2"}),
        )))
        .expect("the second keep");

    assert!(stored_text(&conn).contains("ORD-900: Renamed"));
    let served = Claims(&conn).read().expect("the kept read");
    assert_eq!(served["rows"][0]["parent"]["title"], "ORD-900: Renamed");
    assert_eq!(served["at"], "T2");
    forget_kept_reads();
    let parsed = Claims(&conn).read().expect("the read parsed again");
    assert_eq!(parsed["rows"][0]["parent"]["title"], "ORD-900: Renamed");
    assert_eq!(parsed["at"], "T2");
}

#[test]
fn a_failed_read_s_marks_come_and_go_with_the_head() {
    let conn = conn();
    let steps = [
        json!({"at": "T1"}),
        json!({"at": "T1", "failedAt": "T2", "refused": false}),
        json!({"at": "T3"}),
    ];
    for head in steps {
        let read = headed(big_read("one"), head.clone());
        Claims(&conn)
            .keep_read(Arc::new(read.clone()))
            .expect("the keep");
        forget_kept_reads();

        let served = Claims(&conn).read().expect("the read");

        assert_eq!(top_fields(&served), top_fields(&read), "{head}");
        assert_eq!(*served, read, "{head}");
    }
}

#[test]
fn a_database_with_no_head_reads_as_before() {
    let conn = conn();
    let text = headed(
        one_story("ORD-1", "ORD-728"),
        json!({"at": "T1", "failedAt": "T2", "refused": true}),
    )
    .to_string();
    keep::Keep::on(&conn)
        .serve_put_all(&[(READ, &text), (READ_VERSION, "1-old")])
        .expect("an older release's read");

    let served = Claims(&conn).read().expect("the read");

    let stored: Value = serde_json::from_str(&text).expect("the text parses");
    assert_eq!(*served, stored);
}

#[test]
fn the_story_map_is_not_built_again_for_the_same_tickets() {
    let conn = conn();
    reset_story_maps();
    Claims(&conn)
        .keep_read(Arc::new(headed(big_read("one"), json!({"at": "T1"}))))
        .expect("the first keep");
    Claims(&conn)
        .keep_read(Arc::new(headed(big_read("one"), json!({"at": "T2"}))))
        .expect("the second keep");
    assert_eq!(Claims(&conn).story_of(&tk("ORD-4")), Some(tk("ORD-3")));

    assert_eq!(story_maps(), 1);
}

#[test]
fn a_checked_read_tells_nothing_kept_from_a_read_that_failed() {
    let (dir, conn) = file_db("checked-read");
    assert_eq!(Claims(&conn).read_checked().expect("a fresh read"), None);

    let read = one_story("ORD-1", "ORD-728");
    Claims(&conn)
        .keep_read(Arc::new(read.clone()))
        .expect("keep the read");
    assert_eq!(
        Claims(&conn)
            .read_checked()
            .expect("the kept read")
            .as_deref(),
        Some(&read)
    );

    crate::testhelp::TestDb::rename_table(&dir.join("pr-watch.db"), "serve", "serve_gone")
        .expect("rename serve");
    assert!(Claims(&conn).read_checked().is_err());
    assert_eq!(Claims(&conn).read(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

fn kept_tree(conn: &Db) -> Arc<Value> {
    Claims(conn).read().expect("the kept read")
}

fn new_head(at: &str) -> ReadHead {
    ReadHead::of(&json!({"at": at}))
}

fn first_keep(conn: &Db) {
    let head = json!({"at": "T1", "failedAt": "T0"});
    Claims(conn)
        .keep_read(Arc::new(headed(big_read("one"), head)))
        .expect("the first keep");
}

#[test]
fn the_same_tickets_keep_their_tree_and_story_map_and_take_the_new_head() {
    let (dir, conn) = file_db("same-tickets");
    reset_story_maps();
    first_keep(&conn);
    let first_text = stored_text(&conn);
    let kept = kept_tree(&conn);
    let address = Arc::as_ptr(&kept);

    let (read, done) = Claims(&conn).keep_same(kept, new_head("T2"));

    done.expect("the second keep");
    let expected = headed(big_read("one"), json!({"at": "T2"}));
    assert_eq!(*read, expected);
    assert_eq!(Arc::as_ptr(&read), address);
    assert!(Arc::ptr_eq(&read, &kept_tree(&conn)));
    assert_eq!(Claims(&conn).story_of(&tk("ORD-4")), Some(tk("ORD-3")));
    assert_eq!(story_maps(), 1);
    assert_eq!(stored_text(&conn), first_text);

    forget_kept_reads();
    let reader = store::open(&dir.join("pr-watch.db")).expect("a second db on the file");
    assert_eq!(*kept_tree(&reader), expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rolled_back_keep_of_the_same_tickets_is_not_served() {
    let conn = conn();
    first_keep(&conn);
    let before = (*kept_tree(&conn)).clone();

    let mut db = &conn;
    let failed: Result<(), Failure> = Db::write_step_in(
        &mut db,
        |db| *db,
        |db| {
            let (_, done) = Claims(db).keep_same(kept_tree(db), new_head("T2"));
            done.expect("the keep before the step stops");
            assert_eq!(kept_tree(db)["at"], "T2");
            Err(prw_types::failure::refused("the round stops"))
        },
    );

    assert!(failed.is_err());
    assert_eq!(*kept_tree(&conn), before);
}

#[test]
fn a_second_holder_of_the_same_tickets_still_sees_its_old_head() {
    let conn = conn();
    first_keep(&conn);
    let first_text = stored_text(&conn);
    let holder = kept_tree(&conn);
    let before = (*holder).clone();

    let (read, done) = Claims(&conn).keep_same(Arc::clone(&holder), new_head("T2"));

    done.expect("the second keep");
    let expected = headed(big_read("one"), json!({"at": "T2"}));
    assert_eq!(*holder, before);
    assert_eq!(*read, expected);
    assert_eq!(*kept_tree(&conn), expected);
    assert_eq!(stored_text(&conn), first_text);
}

#[test]
fn the_same_tickets_win_over_a_read_another_process_stored_meanwhile() {
    let conn = conn();
    first_keep(&conn);
    let kept = kept_tree(&conn);
    keep::Keep::on(&conn)
        .serve_put_all(&[
            (READ, &one_story("ORD-9", "ORD-800").to_string()),
            (READ_HEAD, r#"{"at":"T3"}"#),
            (READ_VERSION, "1-other"),
        ])
        .expect("the other process's read");

    let (read, done) = Claims(&conn).keep_same(kept, new_head("T4"));

    done.expect("the keep");
    let expected = headed(big_read("one"), json!({"at": "T4"}));
    assert_eq!(*read, expected);
    assert_eq!(*kept_tree(&conn), expected);
    forget_kept_reads();
    assert_eq!(*kept_tree(&conn), expected);
}

#[test]
fn a_head_its_text_changes_is_served_as_its_text_parses() {
    let conn = conn();
    first_keep(&conn);
    let head = json!({"at": "T2", "took": 1.0715660391465826e-75});

    let (read, done) = Claims(&conn).keep_same(kept_tree(&conn), ReadHead::of(&head));

    done.expect("the keep");
    assert_eq!(*read, headed(big_read("one"), head));
    let stored = keep::Keep::on(&conn)
        .serve_get(READ_HEAD)
        .expect("the stored head")
        .expect("a stored head");
    let stored: Value = serde_json::from_str(&stored).expect("the head parses");
    assert_eq!(*kept_tree(&conn), headed(big_read("one"), stored));
}

#[test]
fn a_failed_keep_of_the_same_tickets_leaves_the_kept_read_and_answers_the_new_one() {
    let (dir, conn) = file_db("same-tickets-fail");
    first_keep(&conn);
    let kept = kept_tree(&conn);
    let address = Arc::as_ptr(&kept);
    let before = (*kept).clone();
    let path = dir.join("pr-watch.db");

    crate::testhelp::TestDb::rename_table(&path, "serve", "serve_gone").expect("break the notes");
    let (read, done) = Claims(&conn).keep_same(kept, new_head("T2"));
    crate::testhelp::TestDb::rename_table(&path, "serve_gone", "serve").expect("mend the notes");

    assert!(done.is_err());
    assert_eq!(*read, headed(big_read("one"), json!({"at": "T2"})));
    let served = kept_tree(&conn);
    assert_eq!(*served, before);
    assert_eq!(Arc::as_ptr(&served), address);
    let _ = std::fs::remove_dir_all(&dir);
}
