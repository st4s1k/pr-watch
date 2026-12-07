use super::*;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(String::new);
    board
}

#[test]
fn the_read_says_waits_unread_and_the_sessions_name_before_its_start() {
    let dir = std::env::temp_dir().join(format!("prw-chat-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    let board = board();
    let read = |conn: &Connection| View::of(&state_dir, conn, &board).read(&chat.id, 0, 300).1;

    let quiet = read(&conn);
    assert_eq!(
        (&quiet["waits"], &quiet["unread"], &quiet["session"]),
        (&json!(false), &json!(false), &json!("PRJ-7-ticket-chat"))
    );
    Chat::add(
        &mut conn,
        &chat.id,
        "session",
        "ask",
        "Which flag?",
        &json!({}),
        200,
    )
    .unwrap();
    let asked = read(&conn);
    assert_eq!(
        (&asked["waits"], &asked["unread"]),
        (&json!(true), &json!(true))
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_ticket_chats_give_the_newest_message_number() {
    let dir = std::env::temp_dir().join(format!("prw-chat-view-last-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    let board = board();
    let last = |conn: &Connection| {
        View::of(&state_dir, conn, &board).ticket_chats(&["PRJ-7"])["chats"]["PRJ-7"]["last"]
            .clone()
    };
    assert_eq!(last(&conn), json!(0), "no message yet");
    for text in ["Which flag?", "The retry one."] {
        Chat::add(
            &mut conn,
            &chat.id,
            "session",
            "text",
            text,
            &json!({}),
            200,
        )
        .unwrap();
    }
    let n = Chat::messages(&conn, &chat.id, 0)
        .last()
        .and_then(|one| one["n"].as_i64())
        .unwrap();
    assert_eq!(last(&conn), json!(n));
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_questions_chat_leaves_the_ticket_row_to_the_tickets_own_chat() {
    let dir = std::env::temp_dir().join(format!("prw-chat-view-question-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let own = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    let question =
        Chat::open_record(&mut conn, &json!({"key": "PRJ-7", "question": "q1"}), 200).unwrap();
    Chat::add(
        &mut conn,
        &question.id,
        "session",
        "text",
        "Which flag?",
        &json!({}),
        300,
    )
    .unwrap();
    let board = board();
    let row =
        View::of(&state_dir, &conn, &board).ticket_chats(&["PRJ-7"])["chats"]["PRJ-7"].clone();
    assert_eq!(
        (&row["id"], &row["unread"]),
        (&json!(own.id), &json!(false))
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_links_hold_the_projects_of_the_kept_tickets_read_and_none_before_one() {
    let dir = std::env::temp_dir().join(format!("prw-chat-view-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let board = board();
    let projects =
        |conn: &Connection| View::of(&state_dir, conn, &board).links()["projects"].clone();
    assert_eq!(projects(&conn), json!([]));
    let read = json!({"rows": [{"key": "ABC-12"}, {"key": "ABC-13"}, {"key": "DEF-1"}]});
    prw_store::claimed::Claims(&conn).keep_read(&read).unwrap();
    assert_eq!(projects(&conn), json!(["ABC", "DEF"]));
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
