use mockall::predicate::eq;
use prw_core::jira::ticket::{Comment, Person};
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, memory, paragraph, state};

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| {
        Ok(vec![Comment::from_rest(&json!({"id": "77", "body": doc(&[
            heading("Status"), paragraph("built"), heading("For QA"), paragraph("No: not yet"),
        ])}))])
    });
    board.expect_site().returning(|| "https://jira.test".into());
    board
}

fn written(board: &MockTicketBoard, note: &str) -> Reply {
    let conn = memory();
    let dir = state();
    Qa {
        board,
        conn: &conn,
        state_dir: &dir,
        key: "PRJ-1",
        dry_run: false,
    }
    .write(adf::to_adf(note))
}

#[test]
fn the_qa_note_replaces_only_the_for_qa_part() {
    let conn = memory();
    let dir = state();
    let story = tk("PRJ-1");
    let dry = board();
    Qa {
        board: &dry,
        conn: &conn,
        state_dir: &dir,
        key: "PRJ-1",
        dry_run: true,
    }
    .write(adf::to_adf("Open the page.\n"))
    .unwrap();
    assert!(!crate::words::Words::qa_settled(&conn, &story));

    let mut board = board();
    let sent = doc(&[
        heading("Status"),
        paragraph("built"),
        heading("For QA"),
        paragraph("Open the page."),
    ]);
    board
        .expect_edit_comment()
        .with(eq(tk("PRJ-1")), eq("77"), eq(RichText::from(sent)))
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    Qa {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        key: "PRJ-1",
        dry_run: false,
    }
    .write(adf::to_adf("Open the page.\n"))
    .unwrap();
    assert!(crate::words::Words::qa_settled(&conn, &story));

    let mut reset = MockTicketBoard::new();
    reset.expect_site().returning(|| "https://jira.test".into());
    reset.expect_comments().returning(|_| {
        Ok(vec![Comment::from_rest(&json!({"id": "77", "body": doc(&[
            heading("Status"), paragraph("built"), heading("For QA"), paragraph("Open the page."),
        ])}))])
    });
    reset
        .expect_edit_comment()
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    Qa {
        board: &reset,
        conn: &conn,
        state_dir: &dir,
        key: "PRJ-1",
        dry_run: false,
    }
    .write(adf::to_adf("No: not yet\n"))
    .unwrap();
    assert!(!crate::words::Words::qa_settled(&conn, &story));
}

#[test]
fn the_qa_note_names_a_person_with_a_mention_and_a_wrong_name_edits_nothing() {
    let mut board = board();
    board.expect_find_people().returning(|_| {
        Ok(vec![Person {
            account_id: "a-1".parse().ok(),
            display_name: "AnnLee".into(),
            active: true,
            ..Person::default()
        }])
    });
    let refused = written(&board, "Ask @Ann Lee.\n").unwrap_err();
    assert!(refused.line.contains("AnnLee"), "{}", refused.line);
    board
        .expect_edit_comment()
        .withf(|_, _, body| {
            body["content"][3]["content"][1]
                == json!({"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}})
        })
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    written(&board, "Ask @AnnLee for the test user.\n").unwrap();
}
