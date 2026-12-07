use super::*;
use crate::world::{hears, refuses, World, MINE, NOW};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;

#[test]
fn a_chat_is_idle_after_thirty_minutes_and_not_before() {
    assert!(!ChatSession::idle_over(1000, 1000 + IDLE - 1));
    assert!(ChatSession::idle_over(1000, 1000 + IDLE));
}

#[test]
fn chat_keeps_pasted_tokens_as_typed() {
    let dir = std::env::temp_dir().join(format!("prw-chat-token-{}", std::process::id()));
    let state_dir = StateDir::new(&dir);
    let token = "ATATT3xFfGF0abcDEF-secret";
    let request = json!({
        "texts": [{"name": "log", "text": format!("token {token}")}],
        "files": [],
    });
    let offered = Offered::of(&request);
    let kept = offered.keep(&state_dir, "0a1b2c3d", 4);
    assert_eq!(kept.len(), 1);
    let path = kept[0]["path"].as_str().unwrap();
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        format!("token {token}")
    );
    let told = Offered::told(&format!("here is {token}"), &kept);
    assert!(
        told.starts_with(&format!("here is {token}\n[log: ")),
        "{told}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_chat_with_a_name_arg_names_its_session_so() {
    let dir = std::env::temp_dir().join(format!("prw-chat-name-{}", std::process::id()));
    let state_dir = StateDir::new(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let mut chat = Chat {
        id: "0a1b2c3d".into(),
        spec: "Chat".into(),
        args: json!({"name": "pr-watch-dev"}),
        session: String::new(),
        state: "stopped".into(),
        hold: String::new(),
        at: 0,
        last: 0,
        seen: 0,
    };
    assert_eq!(ChatSession::name(&state_dir, &conn, &chat), "pr-watch-dev");
    chat.args = json!({});
    assert_eq!(ChatSession::name(&state_dir, &conn, &chat), "0a1b2c3d-chat");
    std::fs::remove_dir_all(&dir).unwrap();
}

static NOTHING: Value = Value::Null;

fn nothing() -> Offered<'static> {
    Offered::of(&NOTHING)
}

#[test]
fn a_message_is_typed_once_into_the_chats_live_session_and_marks_it_working() {
    let mut w = World::new("typed");
    w.live("chat", "idle");
    let (sessions, programs) = (hears(MINE, "Add the void flag", 1), MockPrograms::new());
    let chat = w.chat.clone();

    ChatSession::of(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &chat,
    )
    .send(&mut w.conn, "Add the void flag", &nothing(), NOW)
    .unwrap();

    assert_eq!(w.record(MINE).state, "working");
    assert_eq!(w.thread()[0]["fields"]["sent"], true);
}

#[test]
fn a_message_the_session_did_not_take_says_so_in_the_thread() {
    let mut w = World::new("untaken");
    w.live("chat", "idle");
    let (sessions, programs) = (refuses(MINE), MockPrograms::new());
    let chat = w.chat.clone();

    let sent = ChatSession::of(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &chat,
    )
    .send(&mut w.conn, "Add the void flag", &nothing(), NOW);

    assert!(sent.is_err());
    assert_eq!(
        w.said("status"),
        ["Its session did not take your message: no session chat-1 is running"]
    );
}

#[test]
fn a_key_the_session_did_not_take_is_said_in_the_chat_and_sent_once_later() {
    let mut w = World::new("key");
    w.live("chat", "idle");
    let line = "PR Watch: PRJ-9 is created in Jira";
    let n = Chat::add(
        &mut w.conn,
        &w.chat.id,
        "app",
        "changed",
        "PRJ-9",
        &json!({}),
        NOW,
    )
    .unwrap();
    let programs = MockPrograms::new();
    let chat = w.chat.clone();

    ChatSession::of(
        &w.state_dir,
        &refuses(MINE),
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &chat,
    )
    .hear(&mut w.conn, "PRJ-9", n, line, NOW);
    ChatSession::sweep(
        &w.state_dir,
        &hears(MINE, line, 1),
        &programs,
        &mut w.conn,
        NOW + 60,
    );
    ChatSession::sweep(
        &w.state_dir,
        &MockSessions::new(),
        &programs,
        &mut w.conn,
        NOW + 120,
    );

    let said = w.said("status");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("Its session did not take the key PRJ-9: no session chat-1 is running"),
        "{said:?}"
    );
}

#[test]
fn hear_with_no_live_session_sends_nothing() {
    let mut w = World::new("nolive");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let chat = w.chat.clone();

    ChatSession::of(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &chat,
    )
    .hear(&mut w.conn, "PRJ-9", 1, "PR Watch: PRJ-9", NOW);

    assert_eq!(w.thread(), [] as [Value; 0]);
}

#[test]
fn your_message_while_an_ask_waits_goes_to_the_told_session_with_the_ask_mark() {
    let mut w = World::new("askwaits");
    w.live("chat", "idle");
    w.session("PRJ-1-plan", "plan", "idle");
    let asked = Ask {
        chat: w.chat.id.clone(),
        session: "PRJ-1-plan".into(),
        n: 1,
        at: NOW,
        text: "Add it".into(),
        state: "sent".into(),
    };
    assert!(asked.asked_back(&mut w.conn, NOW));
    let mark = format!("[chat {} · ask 1] The second one", w.chat.id);
    let (sessions, programs) = (hears("PRJ-1-plan", &mark, 1), MockPrograms::new());
    let chat = w.chat.clone();

    ChatSession::of(
        &w.state_dir,
        &sessions,
        &programs,
        &MockProvider::new(),
        &MockNotifier::new(),
        &chat,
    )
    .send(&mut w.conn, "The second one", &nothing(), NOW)
    .unwrap();

    assert_eq!(w.record(MINE).state, "idle");
}

#[test]
fn a_chat_idle_for_30_minutes_stops_with_its_line_and_its_host_is_ended_once() {
    let mut w = World::new("idle");
    w.live("chat", "idle");
    let mut sessions = MockSessions::new();
    let mine_id: prw_types::SessionId = MINE.parse().unwrap();
    sessions
        .expect_end()
        .with(mockall::predicate::eq(mine_id))
        .times(1)
        .returning(|_| Ok(()));
    let mut asked = 0;
    sessions.expect_info().returning(move |id| {
        asked += 1;
        if asked == 1 {
            Ok(json!({}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .times(1)
        .returning(|_| Ok(String::new()));

    ChatSession::sweep(
        &w.state_dir,
        &sessions,
        &programs,
        &mut w.conn,
        w.chat.last + IDLE,
    );

    assert_eq!(Chat::get(&w.conn, &w.chat.id).unwrap().state, "stopped");
    assert_eq!(w.record(MINE).state, "ended");
    assert_eq!(
        w.said("status"),
        ["Its session ended after 30 idle minutes. Your next message starts it again."]
    );
}

#[test]
fn a_started_chat_whose_session_is_gone_stops_and_says_its_window_went() {
    let mut w = World::new("gone");
    w.live("chat", "ended");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());

    ChatSession::sweep(&w.state_dir, &sessions, &programs, &mut w.conn, NOW + 60);

    assert_eq!(Chat::get(&w.conn, &w.chat.id).unwrap().state, "stopped");
    assert_eq!(
        w.said("status"),
        ["Its session ended: its window went. Your next message starts it again."]
    );
}
