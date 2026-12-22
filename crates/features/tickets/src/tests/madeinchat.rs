use prw_store::store::{self, params};
use prw_types::fresh_dir;
use serde_json::{json, Value};

use super::*;

const TITLE: &str = "A task";

fn read_with(name: &str, draft: &str) -> Result<MadeInChat, MadeInChatUnread> {
    let folder = fresh_dir(&format!("prw-madeinchat-{name}"));
    let conn = store::open(&folder.join("pr-watch.db")).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO drafts (chat, data) VALUES ('c-1', ?1)",
            params![draft],
        )
    })
    .unwrap();
    let read = MadeInChat::read(&conn);
    drop(conn);
    let _ = std::fs::remove_dir_all(folder);
    read
}

fn create_draft(more: (&str, Value)) -> String {
    let mut draft = json!({"mode": "create", "fields": {"project": "PRJ", "summary": TITLE}});
    draft[more.0] = more.1;
    draft.to_string()
}

#[test]
fn a_press_kept_by_an_older_version_holds_the_title_of_its_draft() {
    for (name, kept) in [
        ("time", ("unanswered", json!(1_000_000))),
        ("true", ("unanswered", json!(true))),
        ("pressing", ("pressing", json!({"pid": 1, "at": 1_000_000}))),
    ] {
        let made = read_with(name, &create_draft(kept)).unwrap();

        assert!(made.has("PRJ-40", TITLE), "{name}");
        assert!(!made.has("PRJ-41", "Another task"), "{name}");
        assert!(!made.has("PRJX-40", TITLE), "{name}");
    }
}

fn lost_press() -> Value {
    json!({"at": 1_000_000, "fields": {"project": "PRJ", "summary": TITLE}, "body": ""})
}

fn edit_draft(more: (&str, Value)) -> String {
    let mut draft = json!({"mode": "edit", "key": "PRJ-7", "fields": {"project": "PRJ", "summary": "Another task"}});
    draft[more.0] = more.1;
    draft.to_string()
}

#[test]
fn a_draft_that_now_changes_a_ticket_still_holds_the_title_of_its_lost_press() {
    let draft = edit_draft(("unanswered", json!([lost_press()])));

    let made = read_with("edit-lost", &draft).unwrap();

    assert!(made.has("PRJ-40", TITLE));
    assert!(!made.has("PRJ-41", "Another task"));
}

#[test]
fn a_press_of_update_holds_no_title() {
    let made = read_with("edit-pressing", &edit_draft(("pressing", lost_press()))).unwrap();

    assert!(!made.has("PRJ-40", TITLE));
}

#[test]
fn a_draft_that_was_never_pressed_holds_nothing_back() {
    let made = read_with("unpressed", &create_draft(("pressing", Value::Null))).unwrap();

    assert!(!made.has("PRJ-40", TITLE));
}

#[test]
fn a_draft_that_is_not_json_is_an_error() {
    let Err(why) = read_with("damaged", "{broken") else {
        panic!("a damaged draft read well");
    };

    let said = why.to_string();
    assert!(said.starts_with("the draft is not JSON: "), "{said}");
    assert!(said.ends_with(", in chat c-1"), "{said}");
}

#[test]
fn kept_titles_that_cannot_be_read_are_an_error() {
    let folder = fresh_dir("prw-madeinchat-titles");
    let conn = store::open(&folder.join("pr-watch.db")).unwrap();
    keep::Keep::on(&conn)
        .note_put("lost-press", "PRJ", "{broken")
        .unwrap();

    let Err(why) = MadeInChat::read(&conn) else {
        panic!("damaged titles read well");
    };

    assert!(
        why.to_string()
            .starts_with("the titles kept from lost presses cannot be read: "),
        "{why}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(folder);
}
