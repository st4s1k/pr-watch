use super::*;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;
use prw_types::fresh_dir;
use std::sync::Arc;

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(String::new);
    board
}

#[test]
fn the_read_says_waits_unread_and_the_sessions_name_before_its_start() {
    let dir = fresh_dir("prw-chat-view");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    let board = board();
    let read = |conn: &Db| View::of(&state_dir, conn, &board).read(&chat.id, 0, 300).1;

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
    let dir = fresh_dir("prw-chat-view-last");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    let board = board();
    let last = |conn: &Db| {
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
    let dir = fresh_dir("prw-chat-view-question");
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
    let dir = fresh_dir("prw-chat-view-links");
    let state_dir = StateDir::new(&dir);
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let board = board();
    let projects = |conn: &Db| View::of(&state_dir, conn, &board).links()["projects"].clone();
    assert_eq!(projects(&conn), json!([]));
    let read = json!({"rows": [{"key": "ABC-12"}, {"key": "ABC-13"}, {"key": "DEF-1"}]});
    prw_store::claimed::Claims(&conn)
        .keep_read(Arc::new(read.clone()))
        .unwrap();
    assert_eq!(projects(&conn), json!(["ABC", "DEF"]));
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn live_read_includes_turn_activity_while_busy_and_omits_it_when_idle() {
    let dir = fresh_dir("prw-chat-view-activity");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"key": "PRJ-8"}), 100).unwrap();
    let sid: prw_types::SessionId = "PRJ-8-ticket-chat".parse().unwrap();
    let rec = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Chat,
        ..prw_sessions::record::Record::new(sid.clone())
    };
    prw_sessions::record::Record::claim(&mut conn, &rec, false).unwrap();
    prw_sessions::record::Record::set_state(&mut conn, &sid, prw_sessions::Session::Working)
        .unwrap();
    Chat::set(&mut conn, &chat.id, Some(sid.as_str()), "started", "").unwrap();
    prw_sessions::did::Done::start_turn(&mut conn, sid.as_str(), 200).unwrap();
    prw_sessions::did::Done::keep(
        &mut conn,
        sid.as_str(),
        prw_core::session::Kind::Chat,
        &json!({
            "tool_name": "Bash",
            "tool_input": {"command": "rg \"title\" crates/"},
            "tool_response": {"exit_code": 1}
        }),
        205,
    )
    .unwrap();
    prw_sessions::did::Done::keep(
        &mut conn,
        sid.as_str(),
        prw_core::session::Kind::Chat,
        &json!({
            "tool_name": "Read",
            "tool_input": {"file_path": "/work/crates/window/src/window.rs"}
        }),
        208,
    )
    .unwrap();

    let board = board();
    let busy = View::of(&state_dir, &conn, &board).read(&chat.id, 0, 212).1;
    assert_eq!(busy["busy"], json!(true));
    assert_eq!(busy["activity"]["durationSecs"], json!(12));
    assert_eq!(
        busy["activity"]["commands"],
        json!([{"command": "rg \"title\" crates/", "failed": true}])
    );
    assert_eq!(
        busy["activity"]["files"],
        json!([{"path": "/work/crates/window/src/window.rs", "name": "window.rs", "edited": false}])
    );

    prw_sessions::record::Record::set_state(&mut conn, &sid, prw_sessions::Session::Idle).unwrap();
    let idle = View::of(&state_dir, &conn, &board).read(&chat.id, 0, 220).1;
    assert_eq!(idle["busy"], json!(false));
    assert_eq!(idle["activity"], Value::Null);

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

fn put_ask(conn: &mut Db, ask: &Value) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO ticket_asks (id, data) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET data = ?2",
            prw_store::store::params![ask["id"].as_str().unwrap_or(""), ask.to_string()],
        )
    })
    .unwrap();
}

#[test]
fn ticket_needed_cards_and_waits_settle_from_ticket_asks_state() {
    let dir = fresh_dir("prw-chat-view-ticket-needed");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    put_ask(
        &mut conn,
        &json!({"id": "ask1", "key": "PRJ-7", "state": "open", "chat": ""}),
    );
    put_ask(
        &mut conn,
        &json!({"id": "ask2", "key": "PRJ-7", "state": "open", "chat": ""}),
    );
    Chat::add(
        &mut conn,
        &chat.id,
        "session",
        "ticket-needed",
        "First follow-up",
        &json!({"id": "ask1", "what": "First follow-up"}),
        200,
    )
    .unwrap();
    Chat::add(
        &mut conn,
        &chat.id,
        "session",
        "ticket-needed",
        "Second follow-up",
        &json!({"id": "ask2", "what": "Second follow-up"}),
        210,
    )
    .unwrap();
    let board = board();
    let read = |conn: &Db| View::of(&state_dir, conn, &board).read(&chat.id, 0, 300).1;
    let ticket_waits = |conn: &Db| {
        View::of(&state_dir, conn, &board).ticket_chats(&["PRJ-7"])["chats"]["PRJ-7"]["waits"]
            .clone()
    };

    let buttons = json!(["Open a ticket\u{2026}", "Chat about it", "Not needed"]);
    let both_open = read(&conn);
    assert_eq!(both_open["waits"], json!(true));
    assert_eq!(ticket_waits(&conn), json!(true));
    assert_eq!(both_open["messages"][0]["settled"], json!(false));
    assert_eq!(both_open["messages"][0]["buttons"], buttons);
    assert_eq!(both_open["messages"][1]["settled"], json!(false));
    assert_eq!(both_open["messages"][1]["buttons"], buttons);

    let draft1 = Chat::open_record(&mut conn, &json!({"needed": "ask1"}), 220).unwrap();
    put_ask(
        &mut conn,
        &json!({"id": "ask1", "key": "PRJ-7", "state": "chat", "chat": draft1.id}),
    );
    let one_open = read(&conn);
    assert_eq!(one_open["waits"], json!(true));
    assert_eq!(ticket_waits(&conn), json!(true));
    assert_eq!(one_open["messages"][0]["settled"], json!(true));
    assert_eq!(one_open["messages"][0]["buttons"], json!([]));
    assert_eq!(one_open["messages"][1]["settled"], json!(false));
    assert_eq!(one_open["messages"][1]["buttons"], buttons);

    for state in ["created", "not needed", "withdrawn"] {
        put_ask(
            &mut conn,
            &json!({"id": "ask2", "key": "PRJ-7", "state": state, "chat": ""}),
        );
        let settled = read(&conn);
        assert_eq!(settled["waits"], json!(false), "{state}");
        assert_eq!(ticket_waits(&conn), json!(false), "{state}");
        assert_eq!(settled["messages"][0]["settled"], json!(true), "{state}");
        assert_eq!(settled["messages"][1]["settled"], json!(true), "{state}");
        assert_eq!(settled["messages"][1]["buttons"], json!([]), "{state}");
    }

    let draft2 = Chat::open_record(&mut conn, &json!({"needed": "ask2"}), 230).unwrap();
    put_ask(
        &mut conn,
        &json!({"id": "ask2", "key": "PRJ-7", "state": "chat", "chat": draft2.id}),
    );
    let both_in_chat = read(&conn);
    assert_eq!(both_in_chat["waits"], json!(false));
    assert_eq!(ticket_waits(&conn), json!(false));
    assert_eq!(both_in_chat["messages"][1]["settled"], json!(true));
    assert_eq!(both_in_chat["messages"][1]["buttons"], json!([]));

    Chat::set(&mut conn, &draft1.id, None, ENDED, "").unwrap();
    let reopened = read(&conn);
    assert_eq!(reopened["waits"], json!(true));
    assert_eq!(ticket_waits(&conn), json!(true));
    assert_eq!(reopened["messages"][0]["settled"], json!(false));
    assert_eq!(reopened["messages"][0]["buttons"], buttons);
    assert_eq!(reopened["messages"][1]["settled"], json!(true));
    assert_eq!(reopened["messages"][1]["buttons"], json!([]));

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
