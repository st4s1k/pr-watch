use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_store::chat::Chat;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::TicketKey;
use serde_json::{json, Value};

use super::*;
use crate::commentseen::CommentSeen;
use crate::newcomments::NewComments;
use crate::step;

const KEY: &str = "PRJ-2";
const DONE: &str = "PRJ-3";
const T0: i64 = 1_762_074_000;
const T1: i64 = T0 + 600;
const T2: i64 = T0 + 3600;

fn db() -> (Db, Registry) {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    step::register(&mut reg);
    (conn, reg)
}

fn comment(id: &str, (account, name): (&str, &str), at: i64, text: &str) -> Value {
    let created = clock::stamp(at).replace('Z', ".000+0000");
    json!({"id": id, "created": created, "author": {"accountId": account, "displayName": name},
        "body": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
        "content": [{"type": "text", "text": text}]}]}})
}

fn page(rows: Vec<(&str, &str)>) -> Value {
    json!({
        "meId": "me-id",
        "rows": rows.into_iter().map(|(key, updated)| {
            json!({"key": key, "mine": true, "updated": updated})
        }).collect::<Vec<_>>(),
    })
}

fn each(
    keys: &[TicketKey],
    read: impl Fn(&TicketKey) -> Vec<Comment>,
) -> Vec<BatchItem<Vec<Comment>>> {
    keys.iter()
        .map(|key| BatchItem::of(key, Ok(read(key))))
        .collect()
}

fn mock_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert!(matches!(prw_core::state::sound::<NewComment>(), Ok(())));
}

#[test]
fn follow_wires_batch_fetch_own_filter_press_and_left_ticket_clear() {
    let (mut conn, reg) = db();
    let mut silent = mock_board();
    silent.expect_comments_of().times(0);
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1"), (DONE, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);
    assert!(NewComment::of(&conn, KEY).state().is_none());

    keep::Keep::on(&conn)
        .note_put("jira-own", &format!("{KEY} 10"), "1")
        .unwrap();
    let mut board = mock_board();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_comments().times(0);
    board
        .expect_comments_of()
        .times(1)
        .withf(|keys| keys.len() == 2)
        .returning(|keys| {
            each(keys, |key| {
                let own = comment("10", ("ana-id", "Ana Lopes"), T0 + 200, "Own note");
                let mine = comment("11", ("me-id", "Me"), T0 + 250, "Mine");
                let theirs = comment(
                    if key.as_str() == KEY { "12" } else { "21" },
                    ("ana-id", "Ana Lopes"),
                    T0 + 300,
                    "Please check",
                );
                vec![
                    Comment::from_rest(&own),
                    Comment::from_rest(&mine),
                    Comment::from_rest(&theirs),
                ]
            })
        });
    let lines = NewComments {
        board: &board,
        data: &page(vec![(KEY, "u2"), (DONE, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_eq!(lines.len(), 2);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));
    assert_eq!(NewComment::of(&conn, DONE).state(), Some(NewComment::New));
    assert!(NewComment::line(&conn, KEY).is_some());

    CommentSeen {
        reg: &reg,
        key: KEY,
        now: T1,
    }
    .press(&mut conn)
    .unwrap();
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::Seen));

    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u2")]),
        now: T2,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, DONE).state(), Some(NewComment::Seen));
}

#[test]
fn a_comment_put_into_the_chat_says_the_clock_time_it_was_written() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let (mut conn, reg) = db();
    let machine = NewComment::of(&conn, KEY);
    NewComment::send(
        machine.advance(CommentEvent::Comment, Who::Check),
        &reg,
        &mut conn,
        T0,
    )
    .unwrap();
    let written = clock::parse("2025-11-02T09:05:00Z").unwrap();
    NewComment::put(
        &conn,
        KEPT,
        KEY,
        &json!({"id": "12", "who": "Ana Lopes", "at": written, "text": "Please check",
            "url": "https://j.test/browse/PRJ-2?focusedCommentId=12"}),
    );
    let state_dir = prw_types::statedir::StateDir::new("/nowhere");
    let chat = Chat::open_record(&mut conn, &json!({"key": KEY}), T1).unwrap();
    let triaged = CommentSeen {
        reg: &reg,
        key: KEY,
        now: T1,
    }
    .into_chat(&mut conn, &state_dir, &chat.id);
    assert!(triaged.is_some());
    assert_eq!(
        Chat::newest(&conn, &chat.id, "say").unwrap()["text"],
        "Ana Lopes commented on PRJ-2 at 09:05: Please check https://j.test/browse/PRJ-2?focusedCommentId=12"
    );
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn due_triages_filters_active_testing_closed_own_and_idempotency() {
    let (mut conn, reg) = db();
    let dir = prw_types::fresh_dir("prw-comment-triage");
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    let rows_v1 = json!({
        "meId": "me-id",
        "rows": [
            {"key": "API-42", "mine": true, "updated": "u1", "status": "In Progress", "category": "indeterminate"},
            {"key": "API-43", "mine": true, "updated": "u1", "status": "Testing", "category": "done"},
            {"key": "API-44", "mine": true, "updated": "u1", "status": "Closed", "category": "done"},
            {"key": "API-45", "mine": true, "updated": "u1", "status": "In Progress", "category": "indeterminate"}
        ]
    });
    crate::read::Read::keep(&mut conn, std::sync::Arc::new(rows_v1.clone()));
    let mut silent = mock_board();
    silent.expect_comments_of().times(0);
    NewComments {
        board: &silent,
        data: &rows_v1,
        now: T0,
    }
    .follow(&reg, &mut conn);

    keep::Keep::on(&conn)
        .note_put("jira-own", "API-45 50", "1")
        .unwrap();
    let rows_v2 = json!({
        "meId": "me-id",
        "rows": [
            {"key": "API-42", "mine": true, "updated": "u2", "status": "In Progress", "category": "indeterminate"},
            {"key": "API-43", "mine": true, "updated": "u2", "status": "Testing", "category": "done"},
            {"key": "API-44", "mine": true, "updated": "u2", "status": "Closed", "category": "done"},
            {"key": "API-45", "mine": true, "updated": "u2", "status": "In Progress", "category": "indeterminate"}
        ]
    });
    crate::read::Read::keep(&mut conn, std::sync::Arc::new(rows_v2.clone()));
    let mut board = mock_board();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_comments_of().times(1).returning(|keys| {
        each(keys, |key| match key.as_str() {
            "API-45" => vec![
                Comment::from_rest(&comment(
                    "50",
                    ("ana-id", "Ana Lopes"),
                    T0 + 200,
                    "PR Watch status",
                )),
                Comment::from_rest(&comment("51", ("me-id", "Me"), T0 + 250, "My own comment")),
            ],
            _ => vec![Comment::from_rest(&comment(
                "12",
                ("ana-id", "Ana Lopes"),
                T0 + 300,
                "QA found a regression",
            ))],
        })
    });
    NewComments {
        board: &board,
        data: &rows_v2,
        now: T1,
    }
    .follow(&reg, &mut conn);

    assert_eq!(
        NewComment::of(&conn, "API-44").state(),
        Some(NewComment::New)
    );
    assert!(NewComment::line(&conn, "API-44").is_some());
    assert!(NewComment::of(&conn, "API-45").state().is_none());

    let due = NewComment::due_triages(&conn, &state_dir);
    let due_keys: Vec<&str> = due.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(due_keys, vec!["API-42", "API-43"]);

    for one in &due {
        NewComment::mark_triaged(&conn, &one.key, &one.comment_id);
    }
    assert_eq!(NewComment::due_triages(&conn, &state_dir), Vec::new());

    let rows_v3 = json!({
        "meId": "me-id",
        "rows": [
            {"key": "API-42", "mine": true, "updated": "u3", "status": "In Progress", "category": "indeterminate"}
        ]
    });
    crate::read::Read::keep(&mut conn, std::sync::Arc::new(rows_v3.clone()));
    let mut board2 = mock_board();
    board2
        .expect_site()
        .return_const("https://j.test".to_string());
    board2.expect_comments_of().times(1).returning(|keys| {
        each(keys, |_| {
            vec![
                Comment::from_rest(&comment("12", ("ana-id", "Ana Lopes"), T0 + 300, "First")),
                Comment::from_rest(&comment("13", ("ana-id", "Ana Lopes"), T0 + 500, "Second")),
            ]
        })
    });
    NewComments {
        board: &board2,
        data: &rows_v3,
        now: T2,
    }
    .follow(&reg, &mut conn);

    let due_again = NewComment::due_triages(&conn, &state_dir);
    assert_eq!(due_again.len(), 1);
    assert_eq!(due_again[0].key, "API-42");
    assert_eq!(due_again[0].comment_id, "13");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manual_chat_open_does_not_retrigger_already_triaged_comment() {
    let (mut conn, reg) = db();
    let machine = NewComment::of(&conn, "API-42");
    NewComment::send(
        machine.advance(CommentEvent::Comment, Who::Check),
        &reg,
        &mut conn,
        T0,
    )
    .unwrap();
    NewComment::put(
        &conn,
        KEPT,
        "API-42",
        &json!({"id": "12", "who": "Ana Lopes", "at": T0 + 100, "text": "Please check",
            "url": "https://j.test/browse/API-42?focusedCommentId=12"}),
    );
    NewComment::mark_triaged(&conn, "API-42", "12");
    let state_dir = prw_types::statedir::StateDir::new("/nowhere");
    let chat = Chat::open_record(&mut conn, &json!({"key": "API-42"}), T1).unwrap();
    let triaged = CommentSeen {
        reg: &reg,
        key: "API-42",
        now: T1,
    }
    .into_chat(&mut conn, &state_dir, &chat.id);
    assert!(triaged.is_none());
    assert_eq!(
        NewComment::of(&conn, "API-42").state(),
        Some(NewComment::Seen)
    );
    assert!(Chat::newest(&conn, &chat.id, "say").is_none());
}

#[test]
fn into_chat_clears_seen_immediately_while_keeping_triage_pending_until_triaged() {
    let (mut conn, reg) = db();
    let state_dir = prw_types::statedir::StateDir::new("/nowhere");
    crate::read::Read::keep(
        &mut conn,
        std::sync::Arc::new(json!({
            "meId": "me-id",
            "rows": [
                {"key": "API-42", "mine": true, "updated": "u1", "status": "In Progress", "category": "indeterminate"}
            ]
        })),
    );
    let machine = NewComment::of(&conn, "API-42");
    NewComment::send(
        machine.advance(CommentEvent::Comment, Who::Check),
        &reg,
        &mut conn,
        T0,
    )
    .unwrap();
    NewComment::put(
        &conn,
        KEPT,
        "API-42",
        &json!({"id": "12", "who": "Ana Lopes", "at": T0 + 100, "text": "Please check",
            "url": "https://j.test/browse/API-42?focusedCommentId=12"}),
    );
    let chat = Chat::open_record(&mut conn, &json!({"key": "API-42"}), T1).unwrap();
    let triaged = CommentSeen {
        reg: &reg,
        key: "API-42",
        now: T1,
    }
    .into_chat(&mut conn, &state_dir, &chat.id);
    assert!(triaged.is_some());
    assert!(NewComment::triaged_id(&conn, "API-42").is_none());
    assert_eq!(
        NewComment::of(&conn, "API-42").state(),
        Some(NewComment::Seen)
    );
    assert_eq!(
        NewComment::pending_triage_id(&conn, "API-42").as_deref(),
        Some("12")
    );
    let due = NewComment::due_triages(&conn, &state_dir);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].key, "API-42");
    assert_eq!(due[0].comment_id, "12");

    let retried = CommentSeen {
        reg: &reg,
        key: "API-42",
        now: T1 + 5,
    }
    .into_chat(&mut conn, &state_dir, &chat.id);
    assert!(retried.is_some());

    NewComment::mark_triaged(&conn, "API-42", "12");
    assert!(NewComment::pending_triage_id(&conn, "API-42").is_none());
    assert_eq!(NewComment::due_triages(&conn, &state_dir), Vec::new());
}

#[test]
fn into_chat_clears_seen_when_kept_missing_or_ticket_closed_without_starting_triage() {
    let (mut conn, reg) = db();
    let state_dir = prw_types::statedir::StateDir::new("/nowhere");
    crate::read::Read::keep(
        &mut conn,
        std::sync::Arc::new(json!({
            "meId": "me-id",
            "rows": [
                {"key": "API-42", "mine": true, "updated": "u1", "status": "In Progress", "category": "indeterminate"},
                {"key": "API-44", "mine": true, "updated": "u1", "status": "Closed", "category": "done"},
                {"key": "API-43", "mine": true, "updated": "u1", "status": "Testing", "category": "done"}
            ]
        })),
    );
    for key in ["API-42", "API-44", "API-43"] {
        let machine = NewComment::of(&conn, key);
        NewComment::send(
            machine.advance(CommentEvent::Comment, Who::Check),
            &reg,
            &mut conn,
            T0,
        )
        .unwrap();
    }
    for key in ["API-44", "API-43"] {
        NewComment::put(
            &conn,
            KEPT,
            key,
            &json!({"id": "12", "who": "Ana Lopes", "at": T0 + 100, "text": "Please check",
                "url": format!("https://j.test/browse/{key}?focusedCommentId=12")}),
        );
    }

    let missing_chat = Chat::open_record(&mut conn, &json!({"key": "API-42"}), T1).unwrap();
    assert!(CommentSeen {
        reg: &reg,
        key: "API-42",
        now: T1,
    }
    .into_chat(&mut conn, &state_dir, &missing_chat.id)
    .is_none());
    assert_eq!(
        NewComment::of(&conn, "API-42").state(),
        Some(NewComment::Seen)
    );
    assert!(NewComment::pending_triage_id(&conn, "API-42").is_none());

    let closed_chat = Chat::open_record(&mut conn, &json!({"key": "API-44"}), T1).unwrap();
    assert!(CommentSeen {
        reg: &reg,
        key: "API-44",
        now: T1,
    }
    .into_chat(&mut conn, &state_dir, &closed_chat.id)
    .is_none());
    assert_eq!(
        NewComment::of(&conn, "API-44").state(),
        Some(NewComment::Seen)
    );
    assert!(NewComment::pending_triage_id(&conn, "API-44").is_none());
    assert!(Chat::newest(&conn, &closed_chat.id, "say").is_none());

    let testing_chat = Chat::open_record(&mut conn, &json!({"key": "API-43"}), T1).unwrap();
    assert!(CommentSeen {
        reg: &reg,
        key: "API-43",
        now: T1,
    }
    .into_chat(&mut conn, &state_dir, &testing_chat.id)
    .is_some());
    assert_eq!(
        NewComment::of(&conn, "API-43").state(),
        Some(NewComment::Seen)
    );
    assert_eq!(
        NewComment::pending_triage_id(&conn, "API-43").as_deref(),
        Some("12")
    );
}

#[test]
fn answer_or_leaving_ticket_clears_pending_triage_after_seen() {
    let (mut conn, reg) = db();
    let state_dir = prw_types::statedir::StateDir::new("/nowhere");
    let rows_v1 = json!({
        "meId": "me-id",
        "rows": [
            {"key": "API-42", "mine": true, "updated": "u1", "status": "In Progress", "category": "indeterminate"},
            {"key": "API-43", "mine": true, "updated": "u1", "status": "In Progress", "category": "indeterminate"}
        ]
    });
    crate::read::Read::keep(&mut conn, std::sync::Arc::new(rows_v1.clone()));
    let mut silent = mock_board();
    silent.expect_comments_of().times(0);
    NewComments {
        board: &silent,
        data: &rows_v1,
        now: T0,
    }
    .follow(&reg, &mut conn);

    for key in ["API-42", "API-43"] {
        let machine = NewComment::of(&conn, key);
        NewComment::send(
            machine.advance(CommentEvent::Comment, Who::Check),
            &reg,
            &mut conn,
            T0 + 10,
        )
        .unwrap();
        NewComment::put(
            &conn,
            KEPT,
            key,
            &json!({"id": "12", "who": "Ana Lopes", "at": T0 + 100, "text": "Please check",
                "url": format!("https://j.test/browse/{key}?focusedCommentId=12")}),
        );
        let chat = Chat::open_record(&mut conn, &json!({"key": key}), T1).unwrap();
        assert!(CommentSeen {
            reg: &reg,
            key,
            now: T1,
        }
        .into_chat(&mut conn, &state_dir, &chat.id)
        .is_some());
    }

    let rows_v2 = json!({
        "meId": "me-id",
        "rows": [
            {"key": "API-42", "mine": true, "updated": "u2", "status": "In Progress", "category": "indeterminate"}
        ]
    });
    crate::read::Read::keep(&mut conn, std::sync::Arc::new(rows_v2.clone()));
    let mut board = mock_board();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_comments_of().times(1).returning(|keys| {
        each(keys, |_| {
            vec![
                Comment::from_rest(&comment(
                    "12",
                    ("ana-id", "Ana Lopes"),
                    T0 + 100,
                    "Please check",
                )),
                Comment::from_rest(&comment("13", ("me-id", "Me"), T0 + 400, "Answered")),
            ]
        })
    });
    NewComments {
        board: &board,
        data: &rows_v2,
        now: T2,
    }
    .follow(&reg, &mut conn);

    assert!(NewComment::pending_triage_id(&conn, "API-42").is_none());
    assert!(NewComment::pending_triage_id(&conn, "API-43").is_none());
    assert_eq!(NewComment::due_triages(&conn, &state_dir), Vec::new());
}

#[test]
fn put_bubble_deduplicates_by_comment_id() {
    let (mut conn, _) = db();
    let chat = Chat::open_record(&mut conn, &json!({"key": "API-42"}), T1).unwrap();
    let first = CommentTriage::from_kept(
        "API-42",
        "In Progress",
        &json!({"id": "12", "who": "Ana Lopes", "at": T0 + 100, "text": "Please check",
            "url": "https://j.test/browse/API-42?focusedCommentId=12"}),
    );
    let n1 = NewComment::put_bubble(&mut conn, &chat.id, &first, T1).unwrap();
    let n2 = NewComment::put_bubble(&mut conn, &chat.id, &first, T2).unwrap();
    assert_eq!(n1, n2);
    assert_eq!(Chat::messages(&conn, &chat.id, 0).len(), 1);

    let second = CommentTriage::from_kept(
        "API-42",
        "In Progress",
        &json!({"id": "13", "who": "Ana Lopes", "at": T0 + 200, "text": "Follow-up",
            "url": "https://j.test/browse/API-42?focusedCommentId=13"}),
    );
    let n3 = NewComment::put_bubble(&mut conn, &chat.id, &second, T2).unwrap();
    assert_ne!(n3, n1);
    assert_eq!(Chat::messages(&conn, &chat.id, 0).len(), 2);
}
