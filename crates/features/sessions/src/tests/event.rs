use std::path::PathBuf;

use prw_core::cli::Cli;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_store::keep;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::did::{Done, DoneKind};
use crate::event::{Event, ASKING};
use crate::record::Record;
use prw_types::fresh_dir;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = fresh_dir(&format!("prw-event-{tag}-{}", prw_types::clock::now()));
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
    let sid: prw_types::SessionId = id.parse().unwrap();
    let rec = Record {
        kind,
        key: crate::sessionkey::SessionKey::parse(key),
        job: kind.word().into(),
        host: Some(sid.clone()),
        conversation: None,
        since: 1_000_000,
        began: 1_000_000,
        state: "starting".into(),
        folder: folder.into(),
        cli: Cli::Agy,
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &rec, false).unwrap();
}

#[test]
fn agy_start_records_conversation_id_and_sets_working() {
    let dir = Dir::new("start");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "orders-1-review", Kind::Review, "", "/work");
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "orders-1-review");
    let out = event
        .apply("start", &json!({"conversationId": "conv-abc"}).to_string())
        .unwrap();
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert!(parsed.is_object());
    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, &"orders-1-review".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(rec.conversation, "conv-abc".parse().ok());
    assert_eq!(rec.state, "working");
}

#[test]
fn agy_stop_with_fully_idle_false_stays_working() {
    let dir = Dir::new("notidle");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "orders-2-review", Kind::Review, "", "/work");
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "orders-2-review");
    event
        .apply("start", &json!({"conversationId": "conv-2"}).to_string())
        .unwrap();
    let out = event
        .apply("stop", &json!({"fullyIdle": false}).to_string())
        .unwrap();
    assert_eq!(out.trim(), "{}");
    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, &"orders-2-review".parse().unwrap())
        .unwrap()
        .unwrap();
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
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "orders-3-review");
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
    let rec = Record::get(&conn, &"orders-3-review".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(rec.state, "idle");
    assert_eq!(rec.now, "Done reviewing a.txt.");
}

#[test]
fn agy_stop_with_reply_owed_returns_continue_and_respects_continuation_active() {
    let dir = Dir::new("continue");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "chat-1", Kind::Chat, "c1", "/work");
    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO chats (id, spec, args, session, state, at, last) VALUES ('c1', 'Chat', '{}', 'chat-1', 'started', 0, 0)",
        [],
    ))
    .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES ('c1', 1, 1, 'you', 'say', 'hi', '{}')",
        [],
    ))
    .unwrap();
    drop(conn);

    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "chat-1");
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
        .contains("ticket-workflow chat c1 say"));

    let again = event
        .apply(
            "stop",
            &json!({"fullyIdle": true, "continuationActive": true}).to_string(),
        )
        .unwrap();
    assert_eq!(again.trim(), "{}");
    let conn = store::open(&state_dir.db()).unwrap();
    assert_eq!(
        Record::get(&conn, &"chat-1".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "idle"
    );
}

#[test]
fn agy_ask_stores_question_and_tool_or_prompt_clears_it() {
    let dir = Dir::new("ask");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "plan-1", Kind::Plan, "T-1", "/work");
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "plan-1");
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
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "orders-4-review");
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
    let rec = Record::get(&conn, &"orders-4-review".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(rec.state, "working");
    assert_eq!(rec.tool, "reading the code");
    let did = Done::of(&conn, "orders-4-review").unwrap();
    assert_eq!(did.len(), 1);
    assert_eq!(did[0].what, "read `/work/src/lib.rs`");
    drop(conn);

    event
        .apply(
            "tool",
            &json!({
                "toolCall": {
                    "name": "run_command",
                    "args": {"CommandLine": "/app/bin/pr-watch review heartbeat orders 4"}
                }
            })
            .to_string(),
        )
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let did = Done::of(&conn, "orders-4-review").unwrap();
    assert_eq!(did.len(), 2);
    assert!(did[1].book);
    assert_eq!(did[1].what, "pr-watch bookkeeping: review heartbeat");
}

#[test]
fn agy_start_clears_a_stale_asking_note() {
    let dir = Dir::new("start-clears-ask");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "plan-2", Kind::Plan, "T-2", "/work");
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "plan-2");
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

fn insert_provider_session(
    state_dir: &StateDir,
    id: &str,
    cli: Cli,
    kind: Kind,
    key: &str,
    state: &str,
) {
    let mut conn = store::open(&state_dir.db()).unwrap();
    let sid: prw_types::SessionId = id.parse().unwrap();
    let rec = Record {
        kind,
        key: crate::sessionkey::SessionKey::parse(key),
        job: kind.word().into(),
        host: Some(sid.clone()),
        conversation: None,
        since: 1_000_000,
        began: 1_000_000,
        state: state.into(),
        folder: "/work".into(),
        cli,
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    if state != "starting" {
        Record::change(
            &mut conn,
            &sid,
            &crate::record::Change {
                state: Some(match state {
                    "ended" => crate::Session::Ended,
                    "working" => crate::Session::Working,
                    _ => crate::Session::Idle,
                }),
                event: "start",
                ..crate::record::Change::default()
            },
            1_000_001,
        )
        .unwrap();
    }
}

fn write_story(state_dir: &StateDir, key: &str, text: &str) {
    let file = crate::story::StoryLine::of(state_dir).file(key);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[test]
fn a_chat_started_with_no_prompt_is_idle_at_its_start_hook() {
    let dir = Dir::new("quiet-start");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "quiet-chat", Kind::Chat, "", "/work");

    let (sessions, programs) = quiet_mocks();

    Event::of(&state_dir, &sessions, &programs, "quiet-chat")
        .apply("start", "{}")
        .unwrap();

    let conn = store::open(&state_dir.db()).unwrap();
    let record = Record::get(&conn, &"quiet-chat".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.state, "idle");
}

#[test]
fn hook_start_replies_for_both_providers() {
    let dir = Dir::new("hook-start");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    insert_provider_session(
        &state_dir,
        "c-start",
        Cli::Claude,
        Kind::Plan,
        "T-1",
        "starting",
    );
    let claude_out = Event::of(&state_dir, &sessions, &programs, "c-start")
        .apply("start", "{}")
        .unwrap();
    assert_eq!(claude_out, "c-start: start\n");

    insert_provider_session(
        &state_dir,
        "a-start-empty",
        Cli::Agy,
        Kind::Review,
        "",
        "starting",
    );
    let agy_empty = Event::of(&state_dir, &sessions, &programs, "a-start-empty")
        .apply("start", &json!({"conversationId": "c1"}).to_string())
        .unwrap();
    assert_eq!(agy_empty, "{}\n");

    write_story(&state_dir, "T-2", "PR #1 open");
    insert_provider_session(
        &state_dir,
        "a-start-story",
        Cli::Agy,
        Kind::Plan,
        "T-2",
        "starting",
    );
    let agy_story = Event::of(&state_dir, &sessions, &programs, "a-start-story")
        .apply("start", &json!({"conversationId": "c2"}).to_string())
        .unwrap();
    let expected = format!(
        "{}\n",
        json!({"injectSteps": [{"systemMessage": {"systemMessage": "Your story's PRs now:\nPR #1 open"}}]})
    );
    assert_eq!(agy_story, expected);
}

#[test]
fn hook_ask_replies_for_both_providers() {
    let dir = Dir::new("hook-ask");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    insert_provider_session(
        &state_dir,
        "c-ask",
        Cli::Claude,
        Kind::Plan,
        "T-1",
        "starting",
    );
    let claude_out = Event::of(&state_dir, &sessions, &programs, "c-ask")
        .apply("ask", "{}")
        .unwrap();
    assert_eq!(claude_out, "c-ask: ask\n");

    insert_provider_session(&state_dir, "a-ask", Cli::Agy, Kind::Plan, "T-2", "starting");
    let agy_out = Event::of(&state_dir, &sessions, &programs, "a-ask")
        .apply(
            "ask",
            &json!({"toolCall": {"id": "q1", "name": "ask_question", "args": {}}}).to_string(),
        )
        .unwrap();
    assert_eq!(agy_out, "{\"decision\":\"allow\"}\n");
}

#[test]
fn hook_stop_replies_for_both_providers() {
    let dir = Dir::new("hook-stop");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    insert_provider_session(
        &state_dir,
        "c-stop",
        Cli::Claude,
        Kind::Review,
        "",
        "working",
    );
    let claude_out = Event::of(&state_dir, &sessions, &programs, "c-stop")
        .apply("stop", "{}")
        .unwrap();
    assert_eq!(claude_out, "c-stop: stop\n");

    insert_provider_session(
        &state_dir,
        "c-owed",
        Cli::Claude,
        Kind::Chat,
        "c1",
        "working",
    );
    insert_provider_session(&state_dir, "a-owed", Cli::Agy, Kind::Chat, "c2", "working");
    {
        let conn = store::open(&state_dir.db()).unwrap();
        for (chat_id, session_id) in [("c1", "c-owed"), ("c2", "a-owed")] {
            conn.write(|tx| tx.exec(
                "INSERT INTO chats (id, spec, args, session, state, at, last) VALUES (?1, 'Chat', '{}', ?2, 'started', 0, 0)",
                [chat_id, session_id],
            ))
            .unwrap();
            conn.write(|tx| tx.exec(
                "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES (?1, 1, 1, 'you', 'say', 'hi', '{}')",
                [chat_id],
            ))
            .unwrap();
        }
    }
    let claude_owed = Event::of(&state_dir, &sessions, &programs, "c-owed").apply("stop", "{}");
    assert!(matches!(claude_owed, Err(crate::Error::SayInChat(ref id)) if id == "c1"));

    insert_provider_session(&state_dir, "a-stop", Cli::Agy, Kind::Review, "", "working");
    let agy_incomplete = Event::of(&state_dir, &sessions, &programs, "a-stop")
        .apply("stop", &json!({"fullyIdle": false}).to_string())
        .unwrap();
    assert_eq!(agy_incomplete, "{}\n");

    let agy_idle = Event::of(&state_dir, &sessions, &programs, "a-stop")
        .apply("stop", &json!({"fullyIdle": true}).to_string())
        .unwrap();
    assert_eq!(agy_idle, "{}\n");

    let agy_owed = Event::of(&state_dir, &sessions, &programs, "a-owed")
        .apply(
            "stop",
            &json!({"fullyIdle": true, "continuationActive": false}).to_string(),
        )
        .unwrap();
    let expected_reason = crate::Error::SayInChat("c2".into()).to_string();
    assert_eq!(
        agy_owed,
        format!(
            "{}\n",
            json!({"decision": "continue", "reason": expected_reason})
        )
    );
}

#[test]
fn hook_prompt_replies_for_both_providers() {
    let dir = Dir::new("hook-prompt");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    insert_provider_session(
        &state_dir,
        "c-prompt-empty",
        Cli::Claude,
        Kind::Plan,
        "T-1",
        "working",
    );
    let claude_empty = Event::of(&state_dir, &sessions, &programs, "c-prompt-empty")
        .apply("prompt", "{}")
        .unwrap();
    assert_eq!(claude_empty, "");

    write_story(&state_dir, "T-2", "PR #2 open");
    insert_provider_session(
        &state_dir,
        "c-prompt-story",
        Cli::Claude,
        Kind::Plan,
        "T-2",
        "working",
    );
    let claude_story = Event::of(&state_dir, &sessions, &programs, "c-prompt-story")
        .apply("prompt", "{}")
        .unwrap();
    assert_eq!(claude_story, "Your story's PRs now:\nPR #2 open");

    insert_provider_session(
        &state_dir,
        "a-prompt",
        Cli::Agy,
        Kind::Plan,
        "T-3",
        "working",
    );
    let agy_out = Event::of(&state_dir, &sessions, &programs, "a-prompt")
        .apply("prompt", "{}")
        .unwrap();
    assert_eq!(agy_out, "{}\n");
}

#[test]
fn hook_status_replies_for_both_providers() {
    let dir = Dir::new("hook-status");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    insert_provider_session(
        &state_dir,
        "c-status-empty",
        Cli::Claude,
        Kind::Plan,
        "T-1",
        "working",
    );
    insert_provider_session(
        &state_dir,
        "a-status-empty",
        Cli::Agy,
        Kind::Plan,
        "T-2",
        "working",
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "c-status-empty")
            .apply("status", "{}")
            .unwrap(),
        ""
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "a-status-empty")
            .apply("status", "{}")
            .unwrap(),
        ""
    );

    write_story(&state_dir, "T-3", "PR #3 open");
    write_story(&state_dir, "T-4", "PR #3 open");
    insert_provider_session(
        &state_dir,
        "c-status-story",
        Cli::Claude,
        Kind::Plan,
        "T-3",
        "working",
    );
    insert_provider_session(
        &state_dir,
        "a-status-story",
        Cli::Agy,
        Kind::Plan,
        "T-4",
        "working",
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "c-status-story")
            .apply("status", "{}")
            .unwrap(),
        "PR #3 open\n"
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "a-status-story")
            .apply("status", "{}")
            .unwrap(),
        "PR #3 open\n"
    );
}

#[test]
fn hook_ended_replies_for_both_providers() {
    let dir = Dir::new("hook-ended");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    write_story(&state_dir, "T-1", "PR #4 open");
    insert_provider_session(
        &state_dir,
        "c-ended",
        Cli::Claude,
        Kind::Plan,
        "T-1",
        "ended",
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "c-ended")
            .apply("stop", "{}")
            .unwrap(),
        "c-ended has ended\n"
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "c-ended")
            .apply("prompt", "{}")
            .unwrap(),
        "Your story's PRs now:\nPR #4 open"
    );

    insert_provider_session(&state_dir, "a-ended", Cli::Agy, Kind::Plan, "T-1", "ended");
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "a-ended")
            .apply("ask", "{}")
            .unwrap(),
        "{\"decision\":\"allow\"}\n"
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "a-ended")
            .apply("stop", "{}")
            .unwrap(),
        "{}\n"
    );
    assert_eq!(
        Event::of(&state_dir, &sessions, &programs, "a-ended")
            .apply("prompt", "{}")
            .unwrap(),
        "{}\n"
    );
}

#[test]
fn tool_hook_without_args_sets_doing_line_and_clears_asking() {
    let dir = Dir::new("tool-no-args");
    let state_dir = StateDir::new(&dir.0);
    let (sessions, programs) = quiet_mocks();

    insert_provider_session(
        &state_dir,
        "c-no-args",
        Cli::Claude,
        Kind::Plan,
        "T-1",
        "working",
    );
    let claude = Event::of(&state_dir, &sessions, &programs, "c-no-args");
    claude.apply("ask", "{}").unwrap();
    {
        let conn = store::open(&state_dir.db()).unwrap();
        assert!(keep::Keep::on(&conn)
            .note_get(ASKING, "c-no-args")
            .unwrap()
            .is_some());
    }
    claude
        .apply("tool", &json!({"tool_name": "Read"}).to_string())
        .unwrap();
    {
        let conn = store::open(&state_dir.db()).unwrap();
        assert_eq!(
            Record::get(&conn, &"c-no-args".parse().unwrap())
                .unwrap()
                .unwrap()
                .tool,
            "reading the code"
        );
    }
    claude
        .apply("tool", &json!({"tool_name": "AskUserQuestion"}).to_string())
        .unwrap();
    {
        let conn = store::open(&state_dir.db()).unwrap();
        assert!(keep::Keep::on(&conn)
            .note_get(ASKING, "c-no-args")
            .unwrap()
            .is_none());
    }

    insert_provider_session(
        &state_dir,
        "a-no-args",
        Cli::Agy,
        Kind::Plan,
        "T-2",
        "working",
    );
    let agy = Event::of(&state_dir, &sessions, &programs, "a-no-args");
    agy.apply(
        "ask",
        &json!({"toolCall": {"id": "q-1", "name": "ask_question"}}).to_string(),
    )
    .unwrap();
    {
        let conn = store::open(&state_dir.db()).unwrap();
        assert!(keep::Keep::on(&conn)
            .note_get(ASKING, "a-no-args")
            .unwrap()
            .is_some());
    }
    agy.apply(
        "tool",
        &json!({"toolCall": {"name": "read_file"}}).to_string(),
    )
    .unwrap();
    {
        let conn = store::open(&state_dir.db()).unwrap();
        assert_eq!(
            Record::get(&conn, &"a-no-args".parse().unwrap())
                .unwrap()
                .unwrap()
                .tool,
            "reading the code"
        );
    }
    agy.apply(
        "tool",
        &json!({"toolCall": {"name": "ask_question"}}).to_string(),
    )
    .unwrap();
    {
        let conn = store::open(&state_dir.db()).unwrap();
        assert!(keep::Keep::on(&conn)
            .note_get(ASKING, "a-no-args")
            .unwrap()
            .is_none());
    }
}

#[test]
fn session_start_with_compact_source_adds_line_to_chat() {
    let dir = Dir::new("compact-chat");
    let state_dir = StateDir::new(&dir.0);
    let sid = "orders-1-chat".parse().unwrap();
    let chat_id = {
        let mut conn = store::open(&state_dir.db()).unwrap();
        let rec = Record {
            kind: Kind::Chat,
            cli: Cli::Claude,
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &rec, false).unwrap();
        let chat =
            prw_store::chat::Chat::open_record(&mut conn, &json!({"pr": "orders#1"}), 100).unwrap();
        prw_store::chat::Chat::set(&mut conn, &chat.id, Some("orders-1-chat"), "started", "")
            .unwrap();
        chat.id
    };
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "orders-1-chat");
    event
        .apply("start", &json!({"source": "compact"}).to_string())
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let messages = prw_store::chat::Chat::messages(&conn, &chat_id, 0);
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["who"], "app");
    assert_eq!(messages[0]["kind"], "compacted");
    assert_eq!(messages[0]["text"], "Conversation compacted");
    assert_ne!(messages[0]["at"].as_str().unwrap_or(""), "");
}

#[test]
fn session_start_with_other_source_or_other_session_adds_nothing() {
    let dir = Dir::new("compact-other");
    let state_dir = StateDir::new(&dir.0);
    let chat_id = {
        let mut conn = store::open(&state_dir.db()).unwrap();
        for (name, kind) in [
            ("orders-2-chat", Kind::Chat),
            ("orders-2-review", Kind::Review),
        ] {
            let rec = Record {
                kind,
                cli: Cli::Claude,
                ..Record::new(name.parse().unwrap())
            };
            Record::claim(&mut conn, &rec, false).unwrap();
        }
        let chat =
            prw_store::chat::Chat::open_record(&mut conn, &json!({"pr": "orders#2"}), 100).unwrap();
        prw_store::chat::Chat::set(&mut conn, &chat.id, Some("orders-2-chat"), "started", "")
            .unwrap();
        chat.id
    };
    let (sessions, programs) = quiet_mocks();
    let chat_event = Event::of(&state_dir, &sessions, &programs, "orders-2-chat");
    chat_event
        .apply("start", &json!({"source": "startup"}).to_string())
        .unwrap();
    let review_event = Event::of(&state_dir, &sessions, &programs, "orders-2-review");
    review_event
        .apply("start", &json!({"source": "compact"}).to_string())
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    assert_eq!(prw_store::chat::Chat::messages(&conn, &chat_id, 0).len(), 0);
}

#[test]
fn chat_tool_events_record_done_entries_with_category_target_and_failure() {
    let dir = Dir::new("chat-tool-done");
    let state_dir = StateDir::new(&dir.0);
    {
        let mut conn = store::open(&state_dir.db()).unwrap();
        let rec = Record {
            kind: Kind::Chat,
            cli: Cli::Claude,
            ..Record::new("orders-9-chat".parse().unwrap())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
    }
    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "orders-9-chat");
    event.apply("prompt", "{}").unwrap();
    event
        .apply(
            "tool",
            &json!({
                "tool_name": "Bash",
                "tool_input": {"command": "rg \"title\" crates/"},
                "tool_response": {"exit_code": 1}
            })
            .to_string(),
        )
        .unwrap();
    event
        .apply(
            "tool",
            &json!({
                "tool_name": "Read",
                "tool_input": {"file_path": "/work/crates/window/src/window.rs"}
            })
            .to_string(),
        )
        .unwrap();
    event
        .apply(
            "tool",
            &json!({
                "tool_name": "Edit",
                "tool_input": {"file_path": "/work/crates/window/src/table.rs"}
            })
            .to_string(),
        )
        .unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    assert!(Done::keeps(Kind::Chat));
    assert!(Done::turn_began(&conn, "orders-9-chat").is_some());
    let did = Done::of(&conn, "orders-9-chat").unwrap();
    assert_eq!(did.len(), 3);
    assert_eq!(did[0].kind, DoneKind::Command);
    assert_eq!(did[0].target, "rg \"title\" crates/");
    assert!(did[0].failed);
    assert_eq!(did[1].kind, DoneKind::Read);
    assert_eq!(did[1].target, "/work/crates/window/src/window.rs");
    assert!(!did[1].failed);
    assert_eq!(did[2].kind, DoneKind::Edit);
    assert_eq!(did[2].target, "/work/crates/window/src/table.rs");

    Done::clear(&mut conn, "orders-9-chat").unwrap();
    assert_eq!(Done::of(&conn, "orders-9-chat").unwrap(), []);
    assert!(Done::turn_began(&conn, "orders-9-chat").is_none());
}

#[test]
fn done_keep_preserves_insertion_order_within_the_same_second() {
    let dir = Dir::new("done-keep-order");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    Done::keep(
        &mut conn,
        "orders-10-chat",
        Kind::Chat,
        &json!({
            "tool_name": "Bash",
            "tool_input": {"command": "git status"}
        }),
        100,
    )
    .unwrap();
    Done::keep(
        &mut conn,
        "orders-10-chat",
        Kind::Chat,
        &json!({
            "tool_name": "Read",
            "tool_input": {"file_path": "/work/a.rs"}
        }),
        100,
    )
    .unwrap();
    Done::keep(
        &mut conn,
        "orders-10-chat",
        Kind::Chat,
        &json!({
            "tool_name": "Edit",
            "tool_input": {"file_path": "/work/b.rs"}
        }),
        100,
    )
    .unwrap();
    Done::keep(
        &mut conn,
        "orders-10-chat",
        Kind::Chat,
        &json!({
            "tool_name": "Read",
            "tool_input": {"file_path": "/work/c.rs"}
        }),
        101,
    )
    .unwrap();
    let kinds: Vec<DoneKind> = Done::of(&conn, "orders-10-chat")
        .unwrap()
        .into_iter()
        .map(|row| row.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            DoneKind::Command,
            DoneKind::Read,
            DoneKind::Edit,
            DoneKind::Read
        ]
    );
}

const TASK: &str = "/review orders#167\nSecond line, \"quoted\".\n";

fn agy_with_task(name: &str) -> (Dir, StateDir) {
    let dir = Dir::new(name);
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "orders-1-review", Kind::Review, "", "/work");
    let mut conn = store::open(&state_dir.db()).unwrap();
    Record::set_first(&mut conn, &"orders-1-review".parse().unwrap(), TASK).unwrap();
    (dir, state_dir)
}

fn review_of(state_dir: &StateDir) -> Record {
    let conn = store::open(&state_dir.db()).unwrap();
    Record::get(&conn, &"orders-1-review".parse().unwrap())
        .unwrap()
        .unwrap()
}

fn heard(state_dir: &StateDir, id: &str, word: &str, payload: &Value) -> String {
    let (sessions, programs) = quiet_mocks();
    Event::of(state_dir, &sessions, &programs, id)
        .apply(word, &payload.to_string())
        .unwrap()
}

fn says(state_dir: &StateDir, word: &str, payload: &Value) -> Value {
    serde_json::from_str(&heard(state_dir, "orders-1-review", word, payload)).unwrap()
}

#[test]
fn the_prompt_hook_hands_an_agy_session_its_task_whole_and_once() {
    let (_dir, state_dir) = agy_with_task("hand-task");

    let started = says(&state_dir, "start", &json!({"conversationId": "conv-1"}));
    assert_eq!(started, json!({}));
    let waiting = review_of(&state_dir);
    assert_eq!(
        (waiting.state.as_str(), waiting.first.as_str()),
        ("starting", TASK)
    );
    assert_eq!(waiting.conversation, "conv-1".parse().ok());

    let call = |number: u32| json!({"conversationId": "conv-1", "invocationNum": number});
    let handed = says(&state_dir, "prompt", &call(0));
    assert_eq!(handed, json!({"injectSteps": [{"userMessage": TASK}]}));
    let working = review_of(&state_dir);
    assert_eq!(
        (working.state.as_str(), working.first.as_str()),
        ("working", "")
    );
    assert!(working.event_at > 0);

    says(
        &state_dir,
        "tool",
        &json!({"toolCall": {"name": "run_command", "args": {}}}),
    );
    assert_eq!(says(&state_dir, "prompt", &call(1)), json!({}));
    assert_eq!(says(&state_dir, "prompt", &call(2)), json!({}));
}

#[test]
fn a_resumed_agy_session_gets_its_task_without_a_start_hook() {
    let (_dir, state_dir) = agy_with_task("hand-resumed");

    let handed = says(&state_dir, "prompt", &json!({"conversationId": "conv-1"}));

    assert_eq!(handed, json!({"injectSteps": [{"userMessage": TASK}]}));
    assert_eq!(review_of(&state_dir).conversation, "conv-1".parse().ok());
}

#[test]
fn the_answer_to_the_opening_line_is_no_turn_and_keeps_the_task() {
    let (_dir, state_dir) = agy_with_task("ready");

    for word in ["tool", "stop"] {
        let reply = says(
            &state_dir,
            word,
            &json!({"conversationId": "conv-1", "fullyIdle": true, "last_assistant_message": "ready"}),
        );
        assert_eq!(reply, json!({}), "{word}");
    }

    let kept = review_of(&state_dir);
    assert_eq!(
        (kept.state.as_str(), kept.first.as_str()),
        ("starting", TASK)
    );
    assert_eq!((kept.event_at, kept.now.as_str()), (0, ""));
}

#[test]
fn a_new_host_run_has_heard_no_hook_word_yet() {
    let (_dir, state_dir) = agy_with_task("new-run");
    says(&state_dir, "prompt", &json!({"conversationId": "conv-1"}));
    assert!(review_of(&state_dir).event_at > 0);

    let mut conn = store::open(&state_dir.db()).unwrap();
    Record::set_first(&mut conn, &"orders-1-review".parse().unwrap(), "go on").unwrap();

    assert_eq!(review_of(&state_dir).event_at, 0);
}

#[test]
fn a_second_opening_line_after_the_task_changes_nothing() {
    const OPENING: &str = "Your task comes in the next message. Use no tool before it. If no message follows, answer \"ready\" and stop.";
    let (_dir, state_dir) = agy_with_task("opened-twice");
    let about = |said: &str| json!({"conversationId": "conv-1", "fullyIdle": true, "lastUserInput": said, "last_assistant_message": said});
    says(&state_dir, "prompt", &about(OPENING));
    says(&state_dir, "stop", &about("Reviewed."));
    let before = review_of(&state_dir);
    assert_eq!(
        (before.state.as_str(), before.now.as_str()),
        ("idle", "Reviewed.")
    );

    for word in ["prompt", "stop"] {
        assert_eq!(says(&state_dir, word, &about(OPENING)), json!({}), "{word}");
        let after = review_of(&state_dir);
        assert_eq!(
            (after.state.as_str(), after.now.as_str()),
            ("idle", "Reviewed."),
            "{word}"
        );
    }
}

#[test]
fn end_event_only_records_end_clears_asking_and_keeps_first_prompt() {
    let dir = Dir::new("end-only-records");
    let state_dir = StateDir::new(&dir.0);
    let sid: prw_types::SessionId = "orders-11-review".parse().unwrap();
    {
        let mut conn = store::open(&state_dir.db()).unwrap();
        let rec = Record {
            kind: Kind::Review,
            pr: "orders#11".into(),
            job: "review".into(),
            host: Some(sid.clone()),
            conversation: "conv-end-11".parse().ok(),
            since: 1_000_000,
            began: 1_000_000,
            state: "starting".into(),
            folder: dir.0.display().to_string(),
            cli: Cli::Claude,
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
        Record::set_first(&mut conn, &sid, "review orders#11").unwrap();
        keep::Keep::on(&conn)
            .note_put(ASKING, sid.as_str(), r#"{"id":"q-1"}"#)
            .unwrap();
    }

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();

    Event::of(&state_dir, &sessions, &programs, sid.as_str())
        .apply("end", &json!({"session_id": "conv-end-11"}).to_string())
        .unwrap();

    let conn = store::open(&state_dir.db()).unwrap();
    let after = Record::get(&conn, &sid).unwrap().unwrap();
    assert_eq!(after.event, "end");
    assert_eq!(after.state, "starting");
    assert!(!after.restarted);
    assert_eq!(after.first, "review orders#11");
    assert!(keep::Keep::on(&conn)
        .note_get(ASKING, sid.as_str())
        .unwrap()
        .is_none());
}

#[test]
fn claude_clear_keeps_session_live_and_tracks_new_conversation_id() {
    let dir = Dir::new("claude-clear");
    let state_dir = StateDir::new(&dir.0);
    let sid: prw_types::SessionId = "orders-12-fix".parse().unwrap();
    {
        let mut conn = store::open(&state_dir.db()).unwrap();
        let rec = Record {
            kind: Kind::Fix,
            pr: "orders#12".into(),
            job: "fix".into(),
            host: Some(sid.clone()),
            conversation: "conv-1".parse().ok(),
            since: 1_000_000,
            began: 1_000_000,
            state: "working".into(),
            folder: dir.0.display().to_string(),
            cli: Cli::Claude,
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
        Record::set_first(&mut conn, &sid, "fix orders#12").unwrap();
    }

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let event = Event::of(&state_dir, &sessions, &programs, sid.as_str());

    for (old, new) in [("conv-1", "conv-2"), ("conv-2", "conv-3")] {
        event
            .apply(
                "end",
                &json!({"session_id": old, "reason": "clear"}).to_string(),
            )
            .unwrap();
        event
            .apply(
                "start",
                &json!({"session_id": new, "source": "clear"}).to_string(),
            )
            .unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        let after = Record::get(&conn, &sid).unwrap().unwrap();
        assert_eq!(after.state, "working");
        assert!(!after.restarted);
        assert_eq!(after.conversation, new.parse().ok());
    }
}

#[test]
fn a_fix_session_whose_last_word_failed_on_the_database_waits_after_its_stop_hook() {
    let dir = Dir::new("own-stop");
    let state_dir = StateDir::new(&dir.0);
    insert_provider_session(
        &state_dir,
        "fix-own",
        Cli::Claude,
        Kind::Fix,
        "orders#167",
        "working",
    );
    let at = "2026-12-09T10:00:00Z";
    let transcript = dir.0.join("transcript.jsonl");
    let lines = [
        json!({"type": "assistant", "timestamp": at, "message": {"content": [
            {"type": "tool_use", "id": "t1", "name": "Bash",
             "input": {"command": "ticket-workflow settled orders 167 f1 fixed"}}]}}),
        json!({"type": "user", "timestamp": at, "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t1", "is_error": true,
             "content": "ticket-workflow: pr-watch.db: database is locked"}]}}),
    ];
    let text: Vec<String> = lines.iter().map(Value::to_string).collect();
    std::fs::write(&transcript, text.join("\n")).unwrap();

    heard(
        &state_dir,
        "fix-own",
        "stop",
        &json!({"transcript_path": transcript.to_str().unwrap()}),
    );

    let conn = store::open(&state_dir.db()).unwrap();
    assert_eq!(
        crate::ownstop::OwnStop::of(&conn, "fix-own").get(),
        Some(crate::ownstop::OwnStopMark {
            state: crate::ownstop::OwnStop::WAITS.into(),
            word: "settled".into(),
            tried: None,
        })
    );
}

#[test]
fn non_fix_sessions_are_not_marked_ownstop_on_database_error() {
    let dir = Dir::new("non-fix-ownstop");
    let state_dir = StateDir::new(&dir.0);
    let at = "2026-12-09T10:00:00Z";
    let transcript = dir.0.join("transcript.jsonl");
    let lines = [
        json!({"type": "assistant", "timestamp": at, "message": {"content": [
            {"type": "tool_use", "id": "t1", "name": "Bash",
             "input": {"command": "ticket-workflow settled orders 167 f1 fixed"}}]}}),
        json!({"type": "user", "timestamp": at, "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t1", "is_error": true,
             "content": "ticket-workflow: pr-watch.db: database is locked"}]}}),
    ];
    let text: Vec<String> = lines.iter().map(Value::to_string).collect();
    std::fs::write(&transcript, text.join("\n")).unwrap();
    let payload = json!({"transcript_path": transcript.to_str().unwrap()});

    for (kind, id) in [
        (Kind::Review, "rev-own"),
        (Kind::Chat, "chat-own"),
        (Kind::Plan, "plan-own"),
    ] {
        insert_provider_session(&state_dir, id, Cli::Claude, kind, "orders#167", "working");
        for word in ["idle", "stop"] {
            heard(&state_dir, id, word, &payload);
            let conn = store::open(&state_dir.db()).unwrap();
            assert_eq!(
                crate::ownstop::OwnStop::of(&conn, id).get(),
                None,
                "{kind:?} on {word}"
            );
        }
    }
}

#[test]
fn agy_subagent_hooks_do_not_overwrite_parent_conversation_or_state() {
    let dir = Dir::new("agy-subagent");
    let state_dir = StateDir::new(&dir.0);
    insert_agy(&state_dir, "chat-sub", Kind::Chat, "c-sub", "/work");
    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO chats (id, spec, args, session, state, at, last) VALUES ('c-sub', 'Chat', '{}', 'chat-sub', 'started', 0, 0)",
            [],
        )
    })
    .unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES ('c-sub', 1, 1, 'you', 'say', 'hi', '{}')",
            [],
        )
    })
    .unwrap();
    drop(conn);

    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, "chat-sub");
    event
        .apply(
            "start",
            &json!({"conversationId": "conv-parent"}).to_string(),
        )
        .unwrap();
    event
        .apply(
            "prompt",
            &json!({"conversationId": "conv-parent", "prompt": "hi"}).to_string(),
        )
        .unwrap();

    let sub_start = event
        .apply(
            "start",
            &json!({"conversationId": "conv-subagent"}).to_string(),
        )
        .unwrap();
    assert_eq!(sub_start.trim(), "{}");

    let sub_prompt = event
        .apply(
            "prompt",
            &json!({"conversationId": "conv-subagent", "prompt": "check"}).to_string(),
        )
        .unwrap();
    assert_eq!(sub_prompt.trim(), "{}");

    let sub_tool = event
        .apply(
            "tool",
            &json!({
                "conversationId": "conv-subagent",
                "toolCall": {
                    "name": "read_file",
                    "args": {"Path": "/work/src/lib.rs"}
                }
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(sub_tool.trim(), "{}");

    let sub_ask = event
        .apply(
            "ask",
            &json!({
                "conversationId": "conv-subagent",
                "toolCall": {
                    "id": "q-sub",
                    "name": "ask_question",
                    "args": {"questions": [{"question": "Pick", "options": ["A", "B"]}]}
                }
            })
            .to_string(),
        )
        .unwrap();
    let ask_parsed: Value = serde_json::from_str(&sub_ask).unwrap();
    assert_eq!(ask_parsed["decision"], "allow");

    let sub_stop = event
        .apply(
            "stop",
            &json!({
                "conversationId": "conv-subagent",
                "fullyIdle": true,
                "continuationActive": false
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(sub_stop.trim(), "{}");

    let conn = store::open(&state_dir.db()).unwrap();
    let rec = Record::get(&conn, &"chat-sub".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(rec.conversation, "conv-parent".parse().ok());
    assert_eq!(rec.state, "working");
    assert_eq!(rec.tool, "");
    assert!(crate::debt::Debt::all(&conn).is_empty());
    assert!(keep::Keep::on(&conn)
        .note_get(ASKING, "chat-sub")
        .unwrap()
        .is_none());
}

#[test]
fn claude_clear_and_compact_still_rotate_conversation_id() {
    let dir = Dir::new("claude-rotate");
    let state_dir = StateDir::new(&dir.0);
    let sid: prw_types::SessionId = "orders-13-fix".parse().unwrap();
    {
        let mut conn = store::open(&state_dir.db()).unwrap();
        let rec = Record {
            kind: Kind::Fix,
            pr: "orders#13".into(),
            job: "fix".into(),
            host: Some(sid.clone()),
            conversation: "conv-1".parse().ok(),
            since: 1_000_000,
            began: 1_000_000,
            state: "working".into(),
            folder: dir.0.display().to_string(),
            cli: Cli::Claude,
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
    }

    let (sessions, programs) = quiet_mocks();
    let event = Event::of(&state_dir, &sessions, &programs, sid.as_str());

    event
        .apply(
            "start",
            &json!({"session_id": "conv-2", "source": "clear"}).to_string(),
        )
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    assert_eq!(
        Record::get(&conn, &sid).unwrap().unwrap().conversation,
        "conv-2".parse().ok()
    );
    drop(conn);

    event
        .apply(
            "start",
            &json!({"session_id": "conv-3", "source": "compact"}).to_string(),
        )
        .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    assert_eq!(
        Record::get(&conn, &sid).unwrap().unwrap().conversation,
        "conv-3".parse().ok()
    );
}

fn quiet_mocks() -> (MockSessions, MockPrograms) {
    (MockSessions::new(), MockPrograms::new())
}
