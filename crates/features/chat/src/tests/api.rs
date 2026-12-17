#![allow(clippy::disallowed_methods)]
use super::*;
use crate::view::View;
use crate::world::{World, MINE, NOW};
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
    .clear(&json!({"id": old.id}))
    .answered(|_| {});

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

#[test]
fn model_restart_while_idle_keeps_opening_card_context() {
    let mut w = World::new("model-idle-card");
    w.live("chat", "idle");
    let mut sessions = MockSessions::new();
    sessions.expect_end().returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    let seen_input = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let seen = std::sync::Arc::clone(&seen_input);
    sessions
        .expect_start()
        .once()
        .returning(move |_, _, _, command| {
            *seen.lock().unwrap() = command.last().cloned().unwrap_or_default();
            Ok(())
        });
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));

    let id = w.chat.id.clone();
    let (status, answer) = Api::new(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut w.conn,
        NOW,
    )
    .with_card("Opening card context for restart")
    .model(&json!({"id": id, "model": "sonnet", "effort": "high"}));

    assert_eq!(status, 200, "{answer}");
    let prompt = seen_input.lock().unwrap().clone();
    assert!(
        prompt.contains("Opening card context for restart"),
        "expected card context in restart prompt, got: {prompt}"
    );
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

#[test]
fn open_returns_before_chips_turn_and_clear_asks_again() {
    use prw_core::cli::provider::Provider;
    use prw_core::plan::Plan;
    use prw_core::process::Failed;
    use prw_core::turn::Turn;
    use prw_core::{PlanError, TurnError};
    use std::path::Path;
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;

    struct BlockingProvider {
        reply: String,
        entered: mpsc::Sender<()>,
        gate: Mutex<mpsc::Receiver<()>>,
    }

    impl Provider for BlockingProvider {
        fn message(&self, _: &Path, _: &str, _: &str) -> Result<String, Failed> {
            Ok(String::new())
        }

        fn turn<'a>(&self, _: &'a Turn<'a>) -> Result<String, TurnError> {
            let _ = self.entered.send(());
            let _ = self
                .gate
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
            Ok(self.reply.clone())
        }

        fn plan(&self) -> Result<Plan, PlanError> {
            Err(PlanError::NotLoggedIn)
        }
    }

    let reply = json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": "chips",
            "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
            "components": [
                {"id": "root", "component": "Row", "children": ["b1", "b2", "b3"]},
                {"id": "t1", "component": "Text", "text": "One"},
                {"id": "b1", "component": "Button", "child": "t1", "action": {"event": {"name": "say", "context": {"text": "Q1?"}}}},
                {"id": "t2", "component": "Text", "text": "Two"},
                {"id": "b2", "component": "Button", "child": "t2", "action": {"event": {"name": "say", "context": {"text": "Q2?"}}}},
                {"id": "t3", "component": "Text", "text": "Three"},
                {"id": "b3", "component": "Button", "child": "t3", "action": {"event": {"name": "say", "context": {"text": "Q3?"}}}}
            ]
        }
    })
    .to_string();

    let w = World::new("api-chips-async");
    let (entered_tx, entered_rx) = mpsc::channel();
    let (gate_tx, gate_rx) = mpsc::channel();
    let provider: Arc<dyn Provider> = Arc::new(BlockingProvider {
        reply,
        entered: entered_tx,
        gate: Mutex::new(gate_rx),
    });
    let notifier: Arc<dyn prw_core::notifier::Notifier> = Arc::new(MockNotifier::new());
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());

    let mut conn = store::open(&w.state_dir.db()).unwrap();
    let (status, opened) = Api::new(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        NOW,
    )
    .with_chips(Arc::clone(&provider), Arc::clone(&notifier))
    .open(&json!({"args": {}}), "");
    assert_eq!(status, 200);
    let first_id = opened["chat"]["id"].as_str().unwrap().to_string();
    assert_eq!(Chat::messages(&conn, &first_id, 0), [] as [Value; 0]);
    drop(conn);

    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    gate_tx.send(()).unwrap();

    let mut found = None;
    for _ in 0..500 {
        let msgs = Chat::messages(&w.conn, &first_id, 0);
        if !msgs.is_empty() {
            found = Some(msgs);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let msgs = found.expect("chips did not arrive after open");
    assert_eq!(msgs[0]["fields"]["surfaceId"], "chips");

    let mut conn = store::open(&w.state_dir.db()).unwrap();
    let (status, cleared) = Api::new(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        NOW + 10,
    )
    .with_chips(Arc::clone(&provider), Arc::clone(&notifier))
    .clear(&json!({"id": first_id}))
    .answered(|_| {});
    assert_eq!(status, 200);
    let second_id = cleared["chat"]["id"].as_str().unwrap().to_string();
    assert_ne!(second_id, first_id);
    drop(conn);

    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    gate_tx.send(()).unwrap();

    let mut found = None;
    for _ in 0..500 {
        let msgs = Chat::messages(&w.conn, &second_id, 0);
        if !msgs.is_empty() {
            found = Some(msgs);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let msgs = found.expect("chips did not arrive after clear");
    assert_eq!(msgs[0]["fields"]["surfaceId"], "chips");
}

#[test]
fn two_quick_opens_claim_once_and_start_one_turn() {
    use prw_core::cli::provider::Provider;
    use prw_core::plan::Plan;
    use prw_core::process::Failed;
    use prw_core::turn::Turn;
    use prw_core::{PlanError, TurnError};
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;

    struct CountingBlockingProvider {
        reply: String,
        calls: AtomicUsize,
        entered: mpsc::Sender<()>,
        gate: Mutex<mpsc::Receiver<()>>,
    }

    impl Provider for CountingBlockingProvider {
        fn message(&self, _: &Path, _: &str, _: &str) -> Result<String, Failed> {
            Ok(String::new())
        }

        fn turn<'a>(&self, _: &'a Turn<'a>) -> Result<String, TurnError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let _ = self.entered.send(());
            let _ = self
                .gate
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
            Ok(self.reply.clone())
        }

        fn plan(&self) -> Result<Plan, PlanError> {
            Err(PlanError::NotLoggedIn)
        }
    }

    let reply = json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": "chips",
            "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
            "components": [
                {"id": "root", "component": "Row", "children": ["b1", "b2", "b3"]},
                {"id": "t1", "component": "Text", "text": "One"},
                {"id": "b1", "component": "Button", "child": "t1", "action": {"event": {"name": "say", "context": {"text": "Q1?"}}}},
                {"id": "t2", "component": "Text", "text": "Two"},
                {"id": "b2", "component": "Button", "child": "t2", "action": {"event": {"name": "say", "context": {"text": "Q2?"}}}},
                {"id": "t3", "component": "Text", "text": "Three"},
                {"id": "b3", "component": "Button", "child": "t3", "action": {"event": {"name": "say", "context": {"text": "Q3?"}}}}
            ]
        }
    })
    .to_string();

    let w = World::new("api-chips-two-opens");
    let (entered_tx, entered_rx) = mpsc::channel();
    let (gate_tx, gate_rx) = mpsc::channel();
    let counter = Arc::new(CountingBlockingProvider {
        reply,
        calls: AtomicUsize::new(0),
        entered: entered_tx,
        gate: Mutex::new(gate_rx),
    });
    let provider: Arc<dyn Provider> = Arc::clone(&counter) as Arc<dyn Provider>;
    let notifier: Arc<dyn prw_core::notifier::Notifier> = Arc::new(MockNotifier::new());
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());

    let mut conn = store::open(&w.state_dir.db()).unwrap();
    let (s1, o1) = Api::new(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        NOW,
    )
    .with_chips(Arc::clone(&provider), Arc::clone(&notifier))
    .open(&json!({"args": {"key": "PRJ-7"}}), "");
    assert_eq!(s1, 200);
    let chat_id = o1["chat"]["id"].as_str().unwrap().to_string();
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get("chat-chips-asked", &chat_id)
            .unwrap()
            .as_deref(),
        Some("1")
    );

    let (s2, o2) = Api::new(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &mut conn,
        NOW + 1,
    )
    .with_chips(Arc::clone(&provider), Arc::clone(&notifier))
    .open(&json!({"args": {"key": "PRJ-7"}}), "");
    assert_eq!(s2, 200);
    assert_eq!(o2["chat"]["id"], chat_id);
    drop(conn);

    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    gate_tx.send(()).unwrap();

    let mut found = None;
    for _ in 0..500 {
        let msgs = Chat::messages(&w.conn, &chat_id, 0);
        if !msgs.is_empty() {
            found = Some(msgs);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(found.is_some());
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(counter.calls.load(Ordering::SeqCst), 1);
}

fn host_up() -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_info().returning(|_| Ok(json!({})));
    sessions
}

fn host_gone() -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
}

fn to_finish(
    w: &mut World,
    sessions: &MockSessions,
    press: impl FnOnce(Api<'_>) -> Closed,
) -> (Vec<String>, (u16, Value)) {
    let (programs, provider, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let api = Api::new(
        &w.state_dir,
        sessions,
        &programs,
        &provider,
        &notifier,
        &mut w.conn,
        NOW,
    );
    let mut handed = Vec::new();
    let answer = press(api).answered(|record| handed.push(record.id.to_string()));
    (handed, answer)
}

#[test]
fn closing_a_chat_hands_back_its_record_while_its_host_is_up() {
    let mut w = World::new("close-hands-back");
    w.live("chat", "working");
    let id = w.chat.id.clone();

    let (handed, answer) = to_finish(&mut w, &host_up(), |mut api| api.close(&json!({"id": id})));

    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(handed, [MINE]);
    assert_eq!(w.record(MINE).state, "ended");
}

#[test]
fn stopping_a_chat_hands_back_its_record_while_its_host_is_up() {
    let mut w = World::new("stop-hands-back");
    w.live("chat", "working");
    let id = w.chat.id.clone();

    let (handed, answer) = to_finish(&mut w, &host_up(), |mut api| api.stop(&json!({"id": id})));

    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(handed, [MINE]);
}

#[test]
fn clearing_a_chat_hands_back_the_closed_chats_record_not_the_new_ones() {
    let mut w = World::new("clear-hands-back");
    w.live("chat", "working");
    let id = w.chat.id.clone();

    let (handed, answer) = to_finish(&mut w, &host_up(), |mut api| api.clear(&json!({"id": id})));

    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(handed, [MINE]);
    assert_ne!(answer.1["chat"]["id"], id);
}

#[test]
fn a_chat_whose_host_is_gone_hands_back_nothing() {
    let mut w = World::new("close-gone-host");
    w.live("chat", "working");
    let id = w.chat.id.clone();

    let (handed, _) = to_finish(&mut w, &host_gone(), |mut api| {
        api.close(&json!({"id": id}))
    });

    assert_eq!(handed, Vec::<String>::new());
}
