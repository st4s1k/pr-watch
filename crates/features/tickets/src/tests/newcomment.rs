use prw_core::jira::ticket::Comment;
use prw_core::table::Registry;
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_store::keep;
use prw_store::store::{self, Connection};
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
const T3: i64 = T0 + 5400;

fn db() -> (Connection, Registry) {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    step::register(&mut reg);
    (conn, reg)
}

fn doc(text: &str) -> Value {
    json!({"type": "doc", "version": 1, "content": [{"type": "paragraph",
        "content": [{"type": "text", "text": text}]}]})
}

fn comment(id: &str, (account, name): (&str, &str), at: i64, body: &Value) -> Value {
    let created = clock::stamp(at).replace('Z', ".000+0000");
    json!({"id": id, "created": created, "author": {"accountId": account, "displayName": name}, "body": body})
}

fn ana(id: &str, at: i64) -> Value {
    comment(
        id,
        ("ana-id", "Ana Lopes"),
        at,
        &doc("Please look at the null case"),
    )
}

fn mine(id: &str, at: i64) -> Value {
    comment(id, ("me-id", "Me"), at, &doc("Fixed, thanks"))
}

fn page(rows: Vec<(&str, &str)>) -> Value {
    json!({
        "meId": "me-id",
        "rows": rows.into_iter().map(|(key, updated)| {
            json!({"key": key, "mine": true, "updated": updated})
        }).collect::<Vec<_>>(),
    })
}

fn board_returning(comments: &[Value]) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    let parsed: Vec<Comment> = comments.iter().map(Comment::from_rest).collect();
    board
        .expect_comments_of()
        .returning(move |keys| each(keys, |_| parsed.clone()));
    board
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
fn someone_elses_comment_turns_the_row_amber_done_ones_too() {
    let (mut conn, reg) = db();
    let mut none = MockTicketBoard::new();
    none.expect_comments_of().times(0);
    NewComments {
        board: &none,
        data: &page(vec![(KEY, "u1"), (DONE, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);
    assert!(NewComment::of(&conn, KEY).state().is_none());

    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_comments_of().returning(|keys| {
        each(keys, |key| {
            let id = if key.as_str() == KEY { "11" } else { "21" };
            vec![Comment::from_rest(&ana(id, T0 + 300))]
        })
    });
    NewComments {
        board: &board,
        data: &page(vec![(KEY, "u2"), (DONE, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);

    for (key, id) in [(KEY, "11"), (DONE, "21")] {
        let kept = NewComment::note(&conn, KEPT, key).unwrap();
        assert_eq!(kept["who"], "Ana Lopes");
        assert!(kept["url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/browse/{key}?focusedCommentId={id}")));
        assert_eq!(NewComment::of(&conn, key).state(), Some(NewComment::New));
    }

    let mut same = MockTicketBoard::new();
    same.expect_comments_of().times(0);
    NewComments {
        board: &same,
        data: &page(vec![(KEY, "u2"), (DONE, "u2")]),
        now: T2,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));
}

#[test]
fn a_mention_says_asks_you() {
    let (mut conn, reg) = db();
    let ask = comment(
        "12",
        ("ana-id", "Ana Lopes"),
        T0 + 300,
        &json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [
            {"type": "mention", "attrs": {"id": "me-id", "text": "@Me"}},
            {"type": "text", "text": " can you take this?"}]}]}),
    );
    let silent = MockTicketBoard::new();
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);
    let board = board_returning(&[ask]);
    NewComments {
        board: &board,
        data: &page(vec![(KEY, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_eq!(
        NewComment::note(&conn, KEPT, KEY).unwrap()["asks"],
        json!(true)
    );
}

#[test]
fn your_own_and_pr_watchs_comments_never_count() {
    let (mut conn, reg) = db();
    let status = comment(
        "31",
        ("me-id", "Me"),
        T0 + 300,
        &json!({"type": "doc", "version": 1, "content": [{"type": "heading", "attrs": {"level": 4},
            "content": [{"type": "text", "text": "Status"}]}]}),
    );
    let silent = MockTicketBoard::new();
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);
    keep::Keep::on(&conn)
        .note_put("jira-own", &format!("{KEY} 33"), "1")
        .unwrap();

    let board = board_returning(&[mine("32", T0 + 300), status, ana("33", T0 + 300)]);
    NewComments {
        board: &board,
        data: &page(vec![(KEY, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_ne!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));
}

#[test]
fn a_comment_before_first_sight_never_counts() {
    let (mut conn, reg) = db();
    let silent = MockTicketBoard::new();
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);
    let board = board_returning(&[ana("11", T0 - 3600)]);
    NewComments {
        board: &board,
        data: &page(vec![(KEY, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_ne!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));
}

#[test]
fn your_newer_comment_clears_it_and_a_status_move_does_not() {
    let (mut conn, reg) = db();
    let silent = MockTicketBoard::new();
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);

    let board_one = board_returning(&[ana("11", T0 + 300)]);
    NewComments {
        board: &board_one,
        data: &page(vec![(KEY, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));

    NewComments {
        board: &board_one,
        data: &page(vec![(KEY, "u3")]),
        now: T2,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));

    let board_answered = board_returning(&[ana("11", T0 + 300), mine("12", T0 + 1800)]);
    NewComments {
        board: &board_answered,
        data: &page(vec![(KEY, "u4")]),
        now: T3,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::Seen));
}

#[test]
fn only_a_changed_updated_reads_comments() {
    let (mut conn, reg) = db();
    let rows = |moved: Option<usize>| -> Value {
        json!({
            "meId": "me-id",
            "rows": (0..20).map(|n| {
                let at = if Some(n) == moved { "moved" } else { "same" };
                json!({"key": format!("PRJ-{}", 100 + n), "mine": true, "updated": at})
            }).collect::<Vec<_>>(),
        })
    };
    let mut none = MockTicketBoard::new();
    none.expect_comments_of().times(0);
    NewComments {
        board: &none,
        data: &rows(None),
        now: T0,
    }
    .follow(&reg, &mut conn);

    let mut one = MockTicketBoard::new();
    one.expect_site().return_const("https://j.test".to_string());
    one.expect_comments_of()
        .times(1)
        .withf(|keys| keys.len() == 1 && keys[0].as_str() == "PRJ-107")
        .returning(|keys| each(keys, |_| vec![Comment::from_rest(&ana("11", T0 + 300))]));
    NewComments {
        board: &one,
        data: &rows(Some(7)),
        now: T1,
    }
    .follow(&reg, &mut conn);

    NewComments {
        board: &none,
        data: &rows(Some(7)),
        now: T2,
    }
    .follow(&reg, &mut conn);
}

#[test]
fn the_link_press_clears_it_and_a_newer_comment_brings_it_back() {
    let (mut conn, reg) = db();
    let silent = MockTicketBoard::new();
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);

    let first = board_returning(&[ana("11", T0 + 300)]);
    NewComments {
        board: &first,
        data: &page(vec![(KEY, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));

    CommentSeen {
        reg: &reg,
        key: KEY,
        now: T1,
    }
    .press(&mut conn)
    .unwrap();
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::Seen));

    NewComments {
        board: &first,
        data: &page(vec![(KEY, "u3")]),
        now: T2,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::Seen));

    let newer = board_returning(&[ana("11", T0 + 300), ana("13", T2 + 900)]);
    NewComments {
        board: &newer,
        data: &page(vec![(KEY, "u4")]),
        now: T3,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));
}

#[test]
fn a_new_comment_of_a_ticket_that_left_your_read_is_cleared() {
    let (mut conn, reg) = db();
    let silent = MockTicketBoard::new();
    NewComments {
        board: &silent,
        data: &page(vec![(KEY, "u1")]),
        now: T0,
    }
    .follow(&reg, &mut conn);

    let first = board_returning(&[ana("11", T0 + 300)]);
    NewComments {
        board: &first,
        data: &page(vec![(KEY, "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::New));

    NewComments {
        board: &silent,
        data: &page(vec![("PRJ-9", "u1")]),
        now: T2,
    }
    .follow(&reg, &mut conn);
    assert_eq!(NewComment::of(&conn, KEY).state(), Some(NewComment::Seen));
}

#[test]
fn the_comments_of_many_keys_come_from_one_call() {
    let (mut conn, reg) = db();
    let silent = MockTicketBoard::new();
    let rows = vec![(KEY, "u1"), (DONE, "u1"), ("PRJ-4", "u1")];
    NewComments {
        board: &silent,
        data: &page(rows),
        now: T0,
    }
    .follow(&reg, &mut conn);

    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_comments().times(0);
    board
        .expect_comments_of()
        .times(1)
        .withf(|keys| keys.len() == 3)
        .returning(|keys| each(keys, |_| vec![Comment::from_rest(&ana("11", T0 + 300))]));
    let lines = NewComments {
        board: &board,
        data: &page(vec![(KEY, "u2"), (DONE, "u2"), ("PRJ-4", "u2")]),
        now: T1,
    }
    .follow(&reg, &mut conn);

    assert_eq!(lines.len(), 3);
    for key in [KEY, DONE, "PRJ-4"] {
        assert_eq!(NewComment::of(&conn, key).state(), Some(NewComment::New));
    }
}
