use super::*;
use crate::store::Db;
use serde_json::json;

fn db() -> Db {
    crate::store::open(std::path::Path::new(":memory:")).expect("an in-memory db")
}

#[test]
fn open_card_chat_reuses_tab_and_clean_chat_opens_a_second() {
    let mut conn = db();
    let card = json!({"key": "API-8120"});
    let first = Chat::open_record(&mut conn, &card, 10).unwrap();
    let again = Chat::open_record(&mut conn, &card, 20).unwrap();
    assert_eq!(first.id, again.id, "a card with an open chat selects it");
    assert_eq!(first.spec, CHAT);

    let clean = Chat::open_record(&mut conn, &json!({}), 30).unwrap();
    let second = Chat::open_record(&mut conn, &json!({}), 40).unwrap();
    assert_ne!(clean.id, second.id, "a clean chat is always a new one");
    assert_eq!(Chat::all(&conn).len(), 3);

    Chat::set(&mut conn, &first.id, None, ENDED, "").unwrap();
    let after = Chat::open_record(&mut conn, &card, 50).unwrap();
    assert_ne!(first.id, after.id, "an ended chat is not selected");
}

#[test]
fn a_chat_is_found_by_its_open_session_and_an_ended_one_is_not() {
    let mut conn = db();
    let chat = Chat::open_record(&mut conn, &json!({"pr": "orders#186"}), 10).unwrap();
    assert!(Chat::for_session(&conn, "orders-186-pr-chat").is_none());
    Chat::set(
        &mut conn,
        &chat.id,
        Some("orders-186-pr-chat"),
        "started",
        "",
    )
    .unwrap();
    assert_eq!(
        Chat::for_session(&conn, "orders-186-pr-chat").map(|found| found.id),
        Some(chat.id.clone())
    );
    assert!(Chat::for_session(&conn, "").is_none());
    Chat::set(&mut conn, &chat.id, None, ENDED, "").unwrap();
    assert!(Chat::for_session(&conn, "orders-186-pr-chat").is_none());
}

#[test]
fn a_chat_is_a_tickets_own_only_when_it_began_on_the_ticket_alone() {
    let mut conn = db();
    let on = |args: Value, conn: &mut Db| Chat::open_record(conn, &args, 10).unwrap();
    let ticket = on(json!({"key": "API-8120"}), &mut conn);
    let pr_of_ticket = on(json!({"pr": "orders#186", "key": "API-8120"}), &mut conn);
    let pr = on(json!({"pr": "orders#186"}), &mut conn);
    let clean = on(json!({}), &mut conn);
    let question = on(json!({"key": "API-8120", "question": "q1"}), &mut conn);
    assert_eq!(ticket.ticket(), Some("API-8120"));
    assert_eq!(question.ticket(), None);
    assert_eq!(pr_of_ticket.ticket(), None);
    assert_eq!(pr.ticket(), None);
    assert_eq!(clean.ticket(), None);
}

#[test]
fn a_chat_names_the_card_it_started_on() {
    let mut conn = db();
    let mut on = |args: Value| {
        Chat::open_record(&mut conn, &args, 10)
            .unwrap()
            .card()
            .map(String::from)
    };
    assert_eq!(
        on(json!({"pr": "orders#186", "key": "API-8135"})).as_deref(),
        Some("orders#186")
    );
    assert_eq!(on(json!({"key": "API-8120"})).as_deref(), Some("API-8120"));
    assert_eq!(on(json!({})), None);
    assert_eq!(on(json!({"needed": "7f3a2b1c"})), None);
}

#[test]
fn claim_undo_says_a_failed_write() {
    let dir = prw_types::fresh_dir("prw-store-claim-undo");
    let path = dir.join("pr-watch.db");
    let mut conn = crate::store::open(&path).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({}), 10).unwrap();
    let n = Chat::add(
        &mut conn,
        &chat.id,
        "app",
        "changed",
        "Auto-fix on",
        &json!({"undo": "token-1"}),
        10,
    )
    .unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "CREATE TRIGGER no_undo BEFORE UPDATE ON chat_messages BEGIN SELECT RAISE(ABORT, 'disk says no'); END;",
            [],
        )
        .unwrap();

    let claimed = Chat::claim_undo(&mut conn, &chat.id, n);

    assert_ne!(
        claimed, None,
        "a failed write must not read as nothing to undo"
    );
    assert_ne!(
        Chat::messages(&conn, &chat.id, 0)[0]["fields"]["undone"],
        true
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
