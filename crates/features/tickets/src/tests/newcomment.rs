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

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<NewComment>().unwrap();
}

#[test]
fn follow_wires_batch_fetch_own_filter_press_and_left_ticket_clear() {
    let (mut conn, reg) = db();
    let mut silent = MockTicketBoard::new();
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
    let mut board = MockTicketBoard::new();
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
    let chat = Chat::open_record(&mut conn, &json!({"key": KEY}), T1).unwrap();
    CommentSeen {
        reg: &reg,
        key: KEY,
        now: T1,
    }
    .into_chat(&mut conn, &chat.id);
    assert_eq!(
        Chat::newest(&conn, &chat.id, "say").unwrap()["text"],
        "Ana Lopes commented on PRJ-2 at 09:05: Please check https://j.test/browse/PRJ-2?focusedCommentId=12"
    );
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
