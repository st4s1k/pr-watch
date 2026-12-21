use super::*;
use prw_core::jira::ticket::{Comment, Person};
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

fn status_body() -> Value {
    json!({"type": "doc", "content": [{"type": "heading", "content": [{"type": "text", "text": "Status"}]}]})
}

fn plain_body() -> Value {
    json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Looks fine"}]}]})
}

fn conn(name: &str) -> Db {
    let dir = std::env::temp_dir().join(format!("prw-own-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    store::open(&StateDir::new(&dir).db()).unwrap()
}

fn by(who: &str, body: Value, id: &str) -> Comment {
    Comment {
        id: id.into(),
        author: Person {
            account_id: who.parse().ok(),
            ..Person::default()
        },
        body,
        ..Comment::default()
    }
}

#[test]
fn a_status_comment_of_yours_and_a_recorded_id_are_own_and_nothing_else_is() {
    let conn = conn("rule");
    keep::Keep::on(&conn)
        .note_put(OWN, "PRJ-1 77", "1")
        .unwrap();
    let own = OwnComments::of(&conn, "me-id");
    assert!(
        own.is_own(&by("me-id", status_body(), "1")),
        "your status comment"
    );
    assert!(
        !own.is_own(&by("me-id", plain_body(), "2")),
        "your own words are yours, not PR Watch's"
    );
    assert!(
        !own.is_own(&by("ana-id", status_body(), "3")),
        "a status comment of someone else"
    );
    assert!(
        !own.is_own(&by("ana-id", plain_body(), "77")),
        "a recorded id on someone else's comment"
    );
    assert!(
        own.is_own(&by("", plain_body(), "77")),
        "a recorded id with no author"
    );
}

#[test]
fn a_plain_text_status_and_no_account_are_read_right() {
    let conn = conn("plain");
    let nobody = OwnComments::of(&conn, "");
    let text = by("", json!("Status: done"), "1");
    assert!(
        !nobody.is_own(&text),
        "with no account of yours no status comment is yours"
    );
    let me = OwnComments::of(&conn, "me-id");
    let text = by("me-id", json!(" status: done"), "1");
    assert!(me.is_own(&text));
}

#[test]
fn a_kept_id_on_someone_elses_comment_is_passed_over_for_yours() {
    let conn = conn("kept-other");
    keep::Keep::on(&conn)
        .note_put(OWN, "PRJ-1 95", "1")
        .unwrap();
    let theirs = by(
        "other-id",
        json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Status update: on staging"}]}]}),
        "95",
    );
    let own = OwnComments::of(&conn, "me-id");
    assert!(own.status(std::slice::from_ref(&theirs)).is_none());
    let mine = by("me-id", status_body(), "91");
    let both = [theirs, mine];
    let picked = own.status(&both).map(|one| one.id.as_str());
    assert_eq!(picked, Some("91"));
}
