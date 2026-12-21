use mockall::predicate::eq;
use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::*;
use crate::docs::{as_me, board_with, doc, heading, kept, memory, paragraph, state};

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}
use crate::qa::Qa;

fn board(body: Value) -> MockTicketBoard {
    let mut raw = json!({"id": "77", "author": {"accountId": "me-id"}});
    raw["body"] = body;
    board_with(vec![Comment::from_rest(&raw)])
}

fn status(note: &str) -> Value {
    doc(&[
        heading("Status"),
        paragraph("built"),
        heading("For QA"),
        paragraph(note),
    ])
}

#[test]
fn a_by_hand_check_goes_under_for_qa_with_the_subtask_key() {
    let mut board = board(status("Open the page."));
    let sent = doc(&[
        heading("Status"),
        paragraph("built"),
        heading("For QA"),
        paragraph("Open the page."),
        paragraph("By hand (API-1): run the nightly job"),
    ]);
    board
        .expect_edit_comment()
        .with(eq(tk("API-9")), eq("77"), eq(RichText::from(sent)))
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    ByHand {
        board: &board,
        conn: &memory(),
        state_dir: &state(),
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
}

#[test]
fn a_story_with_no_status_comment_carries_nothing_and_fails_not() {
    let mut board = board_with(Vec::new());
    board.expect_edit_comment().times(0);
    ByHand {
        board: &board,
        conn: &memory(),
        state_dir: &state(),
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
}

#[test]
fn a_line_already_in_the_comment_sends_nothing() {
    let mut board = board(doc(&[
        heading("Status"),
        heading("For QA"),
        paragraph("By hand (API-1): run the nightly job"),
    ]));
    board.expect_edit_comment().times(0);
    ByHand {
        board: &board,
        conn: &memory(),
        state_dir: &state(),
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
}

#[test]
fn the_same_text_is_carried_once_and_the_next_check_reads_nothing() {
    let mut board = MockTicketBoard::new();
    as_me(&mut board);
    board.expect_comments().times(1).returning(|_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "77",
            "author": {"accountId": "me-id"},
            "body": status("Open the page."),
        }))])
    });
    board.expect_site().returning(|| "https://jira.test".into());
    board
        .expect_edit_comment()
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let (conn, dir) = (memory(), state());
    let by_hand = ByHand {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    };
    assert!(by_hand
        .carry("API-9", "API-1", "run the nightly job")
        .unwrap()
        .is_some());
    assert!(by_hand
        .carry("API-9", "API-1", "run the nightly job")
        .unwrap()
        .is_none());
}

#[test]
fn a_changed_text_is_carried_again_with_its_new_line() {
    let mut board = board(status("Open the page."));
    let sent = |said: &str| {
        RichText::from(doc(&[
            heading("Status"),
            paragraph("built"),
            heading("For QA"),
            paragraph("Open the page."),
            paragraph(said),
        ]))
    };
    for said in [
        "By hand (API-1): run the nightly job",
        "By hand (API-1): run the weekly job",
    ] {
        board
            .expect_edit_comment()
            .with(eq(tk("API-9")), eq("77"), eq(sent(said)))
            .times(1)
            .returning(|_, _, _| Ok(Comment::default()));
    }
    let (conn, dir) = (memory(), state());
    let by_hand = ByHand {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    };
    by_hand
        .carry("API-9", "API-1", "run the nightly job")
        .unwrap();
    by_hand
        .carry("API-9", "API-1", "run the weekly job")
        .unwrap();
}

#[test]
fn the_qa_note_keeps_the_by_hand_checks_of_earlier_subtasks() {
    let before = doc(&[
        heading("For QA"),
        paragraph("No: not yet"),
        paragraph("By hand (API-1): run the nightly job"),
    ]);
    let after = Qa::with_note(&before, vec![paragraph("Open the page.")]);
    assert_eq!(
        after,
        vec![
            heading("For QA"),
            paragraph("Open the page."),
            paragraph("By hand (API-1): run the nightly job"),
        ]
    );
}

#[test]
fn only_a_teammates_status_comment_carries_nothing_and_keeps_nothing() {
    let mut board = board_with(vec![Comment::from_rest(&json!({
        "id": "95",
        "author": {"accountId": "other-id"},
        "body": doc(&[paragraph("Status: on staging"), heading("For QA")]),
    }))]);
    board.expect_edit_comment().times(0);
    let (conn, dir) = (memory(), state());
    let carried = ByHand {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    }
    .carry("API-9", "API-1", "run the nightly job")
    .unwrap();
    assert_eq!(carried, None);
    assert_eq!(Keep::on(&conn).note_get(CARRIED, "API-1").unwrap(), None);
    assert_eq!(kept(&conn), Vec::<String>::new());
}
