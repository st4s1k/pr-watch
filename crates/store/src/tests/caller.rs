use crate::store::Db;
use serde_json::json;

use super::*;
use crate::chat::CHAT;

fn db() -> Db {
    let dir = std::env::temp_dir().join(format!("prw-core-caller-{}", std::process::id()));
    crate::store::open(&dir.join("pr-watch.db")).expect("a db")
}

#[test]
fn a_caller_is_you_your_chat_or_a_session() {
    let mut conn = db();
    let chat = Chat::open_record(&mut conn, &json!({"pr": "orders#7"}), 10).unwrap();
    assert_eq!(chat.spec, CHAT);
    Chat::set(&mut conn, &chat.id, Some("orders-7-pr-chat"), "started", "").unwrap();

    assert_eq!(Caller::named(&conn, "").by(), "you");
    assert_eq!(
        Caller::named(&conn, "orders-7-pr-chat").by(),
        "you via chat"
    );
    assert_eq!(Caller::named(&conn, "plan-x").by(), "session plan-x");
    assert!(Caller::named(&conn, "orders-7-pr-chat")
        .pressed(&["press", "rebase-now", "orders#7"])
        .ends_with(" (you via chat)"));
    let long = Caller::You.pressed(&["press", &"x".repeat(300)]);
    assert!(long.ends_with("… (you)"), "{long}");
    assert_eq!(
        long.chars().count(),
        "pressed:  (you)".len() + 160,
        "{long}"
    );
}
