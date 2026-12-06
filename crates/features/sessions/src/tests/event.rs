use std::path::PathBuf;

use prw_core::cli::Cli;
use prw_core::keep;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::statedir::StateDir;
use prw_core::store;
use serde_json::{json, Value};

use crate::did::Done;
use crate::event::{Event, ASKING};
use crate::record::Record;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-event-{tag}-{}-{}",
            std::process::id(),
            prw_core::clock::now()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn insert_agy(state_dir: &StateDir, id: &str, kind: Kind, key: &str, folder: &str) {
    let mut conn = store::open(&state_dir.db()).unwrap();
    let rec = Record {
        id: id.into(),
        kind,
        key: crate::sessionkey::SessionKey::parse(key),
        job: kind.word().into(),
        host: id.into(),
        claude: String::new(),
        since: 1_000_000,
        began: 1_000_000,
        state: "starting".into(),
        folder: folder.into(),
        cli: Cli::Agy,
        ..Record::default()
    };
    Record::claim(&mut conn, &rec, false).unwrap();
}

#[test]
fn agy_start_records_conversation_id_and_sets_working() {
    let dir = Dir::new("start");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "orders-1-review", Kind::Review, "", "/work");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "orders-1-review");
    let out = event
        .apply("start", &json!({"conversationId": "conv-abc"}).to_string())
        .unwrap();
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert!(parsed.is_object());
    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, "orders-1-review").unwrap().unwrap();
    assert_eq!(rec.claude, "conv-abc");
    assert_eq!(rec.state, "working");
}

#[test]
fn agy_stop_with_fully_idle_false_stays_working() {
    let dir = Dir::new("notidle");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "orders-2-review", Kind::Review, "", "/work");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "orders-2-review");
    event
        .apply("start", &json!({"conversationId": "conv-2"}).to_string())
        .unwrap();
    let out = event
        .apply("stop", &json!({"fullyIdle": false}).to_string())
        .unwrap();
    assert_eq!(out.trim(), "{}");
    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, "orders-2-review").unwrap().unwrap();
    assert_eq!(rec.state, "working");
}

#[test]
fn agy_stop_with_fully_idle_true_sets_idle_and_reads_last_answer() {
    let dir = Dir::new("idle");
    let state_dir = StateDir::new(&dir.0);
    let transcript = dir.0.join("transcript_full.jsonl");
    std::fs::write(
        &transcript,
        include_str!("../../../../core/src/tests/data/agy-transcript.jsonl"),
    )
    .unwrap();
    insert_agy(&state_dir, "orders-3-review", Kind::Review, "", "/work");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "orders-3-review");
    event
        .apply("start", &json!({"conversationId": "conv-3"}).to_string())
        .unwrap();
    let out = event
        .apply(
            "stop",
            &json!({"fullyIdle": true, "transcriptPath": transcript}).to_string(),
        )
        .unwrap();
    assert_eq!(out.trim(), "{}");
    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, "orders-3-review").unwrap().unwrap();
    assert_eq!(rec.state, "idle");
    assert_eq!(rec.now, "Done reviewing a.txt.");
}

#[test]
fn agy_stop_with_reply_owed_returns_continue_and_respects_continuation_active() {
    let dir = Dir::new("continue");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "chat-1", Kind::Chat, "c1", "/work");
    let conn = store::open(&state_dir.db()).unwrap();
    conn.execute(
        "INSERT INTO chats (id, spec, args, session, state, at, last) VALUES ('c1', 'Chat', '{}', 'chat-1', 'started', 0, 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES ('c1', 1, 1, 'you', 'say', 'hi', '{}')",
        [],
    )
    .unwrap();
    drop(conn);

    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "chat-1");
    let out = event
        .apply(
            "stop",
            &json!({"fullyIdle": true, "continuationActive": false}).to_string(),
        )
        .unwrap();
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(parsed["decision"], "continue");
    assert!(parsed["reason"]
        .as_str()
        .unwrap()
        .contains("prw chat c1 say"));

    let again = event
        .apply(
            "stop",
            &json!({"fullyIdle": true, "continuationActive": true}).to_string(),
        )
        .unwrap();
    assert_eq!(again.trim(), "{}");
    let conn = store::open(&state_dir.db()).unwrap();
    assert_eq!(Record::get(&conn, "chat-1").unwrap().unwrap().state, "idle");
}

#[test]
fn agy_ask_stores_question_and_tool_or_prompt_clears_it() {
    let dir = Dir::new("ask");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "plan-1", Kind::Plan, "T-1", "/work");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "plan-1");
    let out = event
        .apply(
            "ask",
            &json!({
                "conversationId": "conv-ask",
                "toolCall": {
                    "id": "q-1",
                    "name": "ask_question",
                    "args": {"questions": [{"question": "Pick", "options": ["A", "B"], "is_multi_select": false}]}
                }
            })
            .to_string(),
        )
        .unwrap();
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(parsed["decision"], "allow");
    let conn = store::open(&state_dir.db()).unwrap();
    assert!(keep::Keep::on(&conn)
        .note_get(ASKING, "plan-1")
        .unwrap()
        .is_some());
    drop(conn);

    event
        .apply(
            "tool",
            &json!({"toolCall": {"name": "ask_question", "args": {}}}).to_string(),
        )
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    assert!(keep::Keep::on(&conn)
        .note_get(ASKING, "plan-1")
        .unwrap()
        .is_none());
}

#[test]
fn agy_tool_sets_doing_line_and_records_review_done() {
    let dir = Dir::new("tool");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "orders-4-review", Kind::Review, "", "/work");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "orders-4-review");
    let out = event
        .apply(
            "tool",
            &json!({
                "toolCall": {
                    "name": "read_file",
                    "args": {"Path": "/work/src/lib.rs"}
                }
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(out.trim(), "{}");
    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, "orders-4-review").unwrap().unwrap();
    assert_eq!(rec.state, "working");
    assert_eq!(rec.tool, "reading the code");
    let did = Done::of(&conn, "orders-4-review").unwrap();
    assert_eq!(did.len(), 1);
    assert_eq!(did[0].what, "read `/work/src/lib.rs`");
}

#[test]
fn agy_start_clears_a_stale_asking_note() {
    let dir = Dir::new("start-clears-ask");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "plan-2", Kind::Plan, "T-2", "/work");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event = Event::of(&state_dir, &sessions, &programs, None, "plan-2");
    event
        .apply(
            "ask",
            &json!({
                "conversationId": "conv-ask-2",
                "toolCall": {
                    "id": "q-2",
                    "name": "ask_question",
                    "args": {"questions": [{"question": "Pick", "options": ["A", "B"]}]}
                }
            })
            .to_string(),
        )
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    assert!(keep::Keep::on(&conn)
        .note_get(ASKING, "plan-2")
        .unwrap()
        .is_some());
    drop(conn);

    event
        .apply(
            "start",
            &json!({"conversationId": "conv-ask-2"}).to_string(),
        )
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    assert!(keep::Keep::on(&conn)
        .note_get(ASKING, "plan-2")
        .unwrap()
        .is_none());
}
