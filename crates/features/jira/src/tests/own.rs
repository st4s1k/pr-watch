use super::*;
use prw_core::statedir::StateDir;
use prw_core::store;
use serde_json::json;

fn status_body() -> Value {
    json!({"type": "doc", "content": [{"type": "heading", "content": [{"type": "text", "text": "Status"}]}]})
}

fn plain_body() -> Value {
    json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Looks fine"}]}]})
}

fn conn(name: &str) -> Connection {
    let dir = std::env::temp_dir().join(format!("prw-own-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    store::open(&StateDir::new(&dir).db()).unwrap()
}

#[test]
fn a_status_comment_of_yours_and_a_recorded_id_are_own_and_nothing_else_is() {
    let conn = conn("rule");
    keep::Keep::on(&conn)
        .note_put(OWN, "PRJ-1 77", "1")
        .unwrap();
    let own = OwnComments::of(&conn, "me-id");
    let by = |who: &str, body: Value, id: &str| json!({"id": id, "author": {"accountId": who}, "body": body});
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
        own.is_own(&by("ana-id", plain_body(), "77")),
        "a recorded id, whoever the author"
    );
}

#[test]
fn a_plain_text_status_and_no_account_are_read_right() {
    let conn = conn("plain");
    let nobody = OwnComments::of(&conn, "");
    let text = json!({"id": "1", "author": {"accountId": ""}, "body": "Status: done"});
    assert!(
        !nobody.is_own(&text),
        "with no account of yours no status comment is yours"
    );
    let me = OwnComments::of(&conn, "me-id");
    let text = json!({"id": "1", "author": {"accountId": "me-id"}, "body": " status: done"});
    assert!(me.is_own(&text));
}
