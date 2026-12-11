use super::*;
use crate::view::View;
use crate::world::{World, NOW};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;

#[test]
fn clear_ends_the_session_and_opens_a_clean_chat_and_the_old_thread_stays_kept() {
    let dir = std::env::temp_dir().join(format!("prw-chat-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let old = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    Chat::add(
        &mut conn,
        &old.id,
        "you",
        "say",
        "Why is it stuck?",
        &json!({}),
        100,
    )
    .unwrap();

    let (status, answer) = Api::new(
        &state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        200,
    )
    .clear(&json!({"id": old.id}));

    assert_eq!(status, 200, "{answer}");
    let clean = answer["chat"]["id"].as_str().unwrap();
    assert_ne!(clean, old.id);
    assert_eq!(Chat::get(&conn, clean).unwrap().args, json!({}));
    assert_eq!(Chat::messages(&conn, clean, 0), [] as [Value; 0]);
    assert_eq!(Chat::get(&conn, &old.id).unwrap().state, "ended");
    assert_eq!(
        Chat::messages(&conn, &old.id, 0)[0]["text"],
        "Why is it stuck?"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_model_request_stores_the_pick_and_the_view_returns_it() {
    let mut w = World::new("model-request");

    let (status, answer) = ask_model(&mut w, "sonnet", "high");

    assert_eq!(status, 200, "{answer}");
    let (_, read) = View::of(&w.state_dir, &w.conn, &board()).read(&w.chat.id, 0, NOW);
    assert_eq!(read["model"]["id"], "sonnet");
    assert_eq!(read["model"]["effort"], "high");
    assert_eq!(read["model"]["face"], "Sonnet \u{b7} high");
}

#[test]
fn a_model_outside_the_providers_list_is_refused() {
    let mut w = World::new("model-refused");

    let (status, answer) = ask_model(&mut w, "gemini-4-neon", "high");

    assert_eq!(status, 409, "{answer}");
    assert_eq!(
        answer["message"],
        "gemini-4-neon does not run on Claude Code"
    );
    assert_eq!(Chat::get(&w.conn, &w.chat.id).unwrap().model, "");
}

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(String::new);
    board
}

fn ask_model(w: &mut World, model: &str, effort: &str) -> (u16, Value) {
    let id = w.chat.id.clone();
    Api::new(
        &w.state_dir,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut w.conn,
        NOW,
    )
    .model(&json!({"id": id, "model": model, "effort": effort}))
}

#[test]
fn a_refused_undo_keeps_its_button_and_a_gone_one_loses_it() {
    let dir = std::env::temp_dir().join(format!("prw-chat-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({}), 100).unwrap();
    for token in ["press refused", "press gone"] {
        Chat::add(
            &mut conn,
            &chat.id,
            "app",
            "changed",
            token,
            &json!({"undo": token}),
            100,
        )
        .unwrap();
    }
    let ns: Vec<i64> = Chat::messages(&conn, &chat.id, 0)
        .iter()
        .map(|one| one["n"].as_i64().unwrap())
        .collect();

    let (refused, _) = Api::new(
        &state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        200,
    )
    .undo(&json!({"id": chat.id, "n": ns[0]}), |_, _, _| {
        Err(Undo::Refused("not now".to_string()))
    });
    let (gone, _) = Api::new(
        &state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        200,
    )
    .undo(&json!({"id": chat.id, "n": ns[1]}), |_, _, _| {
        Err(Undo::Gone)
    });

    assert_eq!((refused, gone), (409, 409));
    let messages = Chat::messages(&conn, &chat.id, 0);
    assert_eq!(messages[0]["fields"]["undone"], false);
    assert_eq!(messages[1]["fields"]["undone"], true);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn send_slash_exit_stops_live_session_and_starts_none_when_idle() {
    let mut w = World::new("slash-exit");
    let id = w.chat.id.clone();

    let ((status, answer), typing) = Api::new(
        &w.state_dir,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut w.conn,
        NOW,
    )
    .send(&json!({"id": id, "text": " /exit "}));

    assert_eq!(status, 200, "{answer}");
    assert!(typing.is_none());
    assert_eq!(Chat::messages(&w.conn, &id, 0), [] as [Value; 0]);
    assert_eq!(Chat::get(&w.conn, &id).unwrap().session, "");

    let record = w.live("chat", "waiting");
    let ((status, answer), typing) = Api::new(
        &w.state_dir,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut w.conn,
        NOW + 10,
    )
    .send(&json!({"id": id, "text": "/exit"}));

    assert_eq!(status, 200, "{answer}");
    assert!(typing.is_none());
    assert_eq!(w.record(record.id.as_str()).state, "ended");
    assert_eq!(Chat::get(&w.conn, &id).unwrap().state, "stopped");
    let messages = Chat::messages(&w.conn, &id, 0);
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["kind"], "status");
    assert_eq!(
        messages[0]["text"],
        "Its session stopped. Your next message starts it again."
    );

    let ((status, answer), typing) = Api::new(
        &w.state_dir,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut w.conn,
        NOW + 20,
    )
    .send(&json!({"id": id, "text": "/other"}));

    assert_eq!(status, 200, "{answer}");
    assert!(typing.is_some());
    let messages = Chat::messages(&w.conn, &id, 0);
    assert_eq!(messages.last().unwrap()["who"], "you");
    assert_eq!(messages.last().unwrap()["text"], "/other");
}
