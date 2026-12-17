use mockall::predicate::eq;
use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, memory, paragraph, state};

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}
use crate::qa::Qa;

fn board(body: Value) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(move |_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "77",
            "body": body.clone(),
        }))])
    });
    board.expect_site().returning(|| "https://jira.test".into());
    board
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
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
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
fn the_same_check_is_added_once() {
    let mut board = board(doc(&[
        heading("Status"),
        heading("For QA"),
        paragraph("By hand (API-1): run the nightly job"),
    ]));
    let again = doc(&[
        heading("Status"),
        heading("For QA"),
        paragraph("By hand (API-1): run the nightly job"),
    ]);
    board
        .expect_edit_comment()
        .with(eq(tk("API-9")), eq("77"), eq(RichText::from(again)))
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
