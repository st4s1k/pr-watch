use prw_store::store::{self, params};
use prw_types::fresh_dir;
use serde_json::{json, Value};

use super::*;

const TITLE: &str = "A task";

fn read_with(name: &str, draft: &str) -> Result<MadeInChat, Failure> {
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

    assert!(why.line.starts_with("the draft is not JSON: "), "{why}");
}
