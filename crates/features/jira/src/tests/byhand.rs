use std::sync::{Arc, Mutex};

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

fn mine(body: Value) -> Comment {
    let mut raw = json!({"id": "77", "author": {"accountId": "me-id"}});
    raw["body"] = body;
    Comment::from_rest(&raw)
}

fn board(body: Value) -> MockTicketBoard {
    board_with(vec![mine(body)])
}

fn for_qa(lines: &[&str]) -> Value {
    let mut nodes = vec![heading("Status"), paragraph("built"), heading("For QA")];
    nodes.extend(lines.iter().map(|line| paragraph(line)));
    doc(&nodes)
}

fn status(note: &str) -> Value {
    for_qa(&[note])
}

fn carried(lines: &[&str], text: &str) -> Value {
    let sent = Arc::new(Mutex::new(Value::Null));
    let seen = Arc::clone(&sent);
    let mut board = board(for_qa(lines));
    board
        .expect_edit_comment()
        .times(1)
        .returning(move |_, _, body| {
            *seen.lock().unwrap() = Value::clone(body);
            Ok(Comment::default())
        });
    ByHand {
        board: &board,
        conn: &memory(),
        state_dir: &state(),
    }
    .carry("API-9", "API-1", text)
    .unwrap();
    let sent = sent.lock().unwrap().clone();
    sent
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
    let nightly = for_qa(&["Open the page.", "By hand (API-1): run the nightly job"]);
    let weekly = for_qa(&["Open the page.", "By hand (API-1): run the weekly job"]);
    let (conn, dir) = (memory(), state());
    for (before, text, sent) in [
        (status("Open the page."), "run the nightly job", &nightly),
        (nightly.clone(), "run the weekly job", &weekly),
    ] {
        let mut board = board(before);
        board
            .expect_edit_comment()
            .with(eq(tk("API-9")), eq("77"), eq(RichText::from(sent.clone())))
            .times(1)
            .returning(|_, _, _| Ok(Comment::default()));
        ByHand {
            board: &board,
            conn: &conn,
            state_dir: &dir,
        }
        .carry("API-9", "API-1", text)
        .unwrap();
    }
}

#[test]
fn a_ticked_step_leaves_one_line_of_the_subtask_in_the_old_ones_place() {
    assert_eq!(
        carried(
            &[
                "By hand (API-1): run the nightly job; look at the page",
                "Open the page.",
            ],
            "look at the page",
        ),
        for_qa(&["By hand (API-1): look at the page", "Open the page."])
    );
}

#[test]
fn a_changed_text_leaves_the_line_of_a_subtask_with_a_longer_number() {
    assert_eq!(
        carried(
            &[
                "By hand (API-11): read the log",
                "By hand (API-1): run the nightly job",
            ],
            "look at the page",
        ),
        for_qa(&[
            "By hand (API-11): read the log",
            "By hand (API-1): look at the page",
        ])
    );
}

#[test]
fn two_old_lines_of_one_subtask_become_one() {
    assert_eq!(
        carried(
            &[
                "By hand (API-1): run the nightly job; look at the page",
                "Open the page.",
                "By hand (API-1): look at the page",
            ],
            "read the log",
        ),
        for_qa(&["By hand (API-1): read the log", "Open the page."])
    );
}

#[test]
fn an_updated_comment_takes_the_kept_line_over_its_own_of_the_same_subtask() {
    let mut body = for_qa(&["By hand (API-1): a", "Open the page."]);
    ByHand::kept(&for_qa(&["By hand (API-1): b"]), &mut body);
    assert_eq!(body, for_qa(&["By hand (API-1): b", "Open the page."]));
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
