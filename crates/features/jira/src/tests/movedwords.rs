use prw_core::jira::ticket::{Comment, Person};
use prw_core::ticketboard::MockTicketBoard;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::docs::{doc, heading, memory, paragraph, state};
use crate::words::Words;

fn status(name: &str, category: &str) -> TicketStatus {
    TicketStatus {
        name: name.into(),
        category: category.into(),
    }
}

fn said(
    board: &MockTicketBoard,
    state_dir: &StateDir,
    moved: bool,
    given: &Given,
    to: &TicketStatus,
) -> String {
    let conn = memory();
    MovedWords {
        up: WordsUp {
            board,
            conn: &conn,
            state_dir,
        },
        key: "ABC-12",
        moved,
    }
    .line(given, to)
    .unwrap()
}

fn differs() -> Given {
    Given::Said(Words::parse("#### Differs from the ticket\nTwo columns.", None).unwrap())
}

#[test]
fn a_move_to_done_with_words_edits_the_comment_and_prints_the_link() {
    let mut board = MockTicketBoard::new();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    board.expect_site().return_const("https://j.test");
    board.expect_comments().times(2).returning(|_| {
        Ok(vec![Comment {
            id: "5".into(),
            author: Person {
                account_id: "me-id".parse().ok(),
                ..Person::default()
            },
            body: doc(&[
                heading("Status"),
                heading("Differs from the ticket"),
                paragraph("Nothing."),
            ]),
            ..Comment::default()
        }])
    });
    board
        .expect_edit_comment()
        .times(2)
        .returning(|_, _, _| Ok(Comment::default()));
    let done = status("Done", "done");
    for moved in [true, false] {
        assert_eq!(
            said(&board, &state(), moved, &differs(), &done),
            "status comment: https://j.test/browse/ABC-12?focusedCommentId=5\n"
        );
    }
}

#[test]
fn a_move_to_done_or_to_the_testers_without_words_says_what_is_owed() {
    let board = MockTicketBoard::new();
    let dir = state();
    for to in [
        status("Closed", "done"),
        status("Ready for testing", "indeterminate"),
        status("In QA", "indeterminate"),
    ] {
        let owed = said(&board, &dir, true, &Given::Missing, &to);
        assert!(
            owed.starts_with("Owed: ")
                && owed.contains("jira transition ABC-12 --words <file>")
                && owed.contains("--words none"),
            "{owed}"
        );
    }
    let done = status("Closed", "done");
    for (what, moved, given, to) in [
        ("a listing", false, &Given::Missing, &done),
        ("said none", true, &Given::Nothing, &done),
        (
            "no end",
            true,
            &Given::Missing,
            &status("In Progress", "indeterminate"),
        ),
    ] {
        assert_eq!(said(&board, &dir, moved, given, to), "", "{what}");
    }
}

#[test]
fn with_finish_in_jira_off_a_move_writes_no_words_and_owes_none() {
    let (board, dir) = (MockTicketBoard::new(), state());
    std::fs::write(
        dir.config(),
        json!({"tickets": {"finish_in_jira": false}}).to_string(),
    )
    .unwrap();
    let done = status("Closed", "done");
    assert_eq!(said(&board, &dir, true, &Given::Missing, &done), "");
    let off = said(&board, &dir, true, &differs(), &done);
    assert!(off.contains("were not written"), "{off}");
}

#[test]
fn a_move_with_for_qa_marks_qa_settled_and_differs_does_not() {
    let comment = Comment {
        id: "5".into(),
        author: Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        },
        body: doc(&[
            heading("Status"),
            heading("Differs from the ticket"),
            paragraph("Nothing."),
            heading("For QA"),
            paragraph("No: not yet"),
        ]),
        ..Comment::default()
    };
    let story: prw_types::TicketKey = "ABC-12".parse().unwrap();
    let done = status("Closed", "done");

    let comment_board = |comment: Comment| {
        let mut board = MockTicketBoard::new();
        board.expect_me().returning(|| {
            Ok(Person {
                account_id: "me-id".parse().ok(),
                ..Person::default()
            })
        });
        board.expect_site().return_const("https://j.test");
        board
            .expect_comments()
            .returning(move |_| Ok(vec![comment.clone()]));
        board
    };

    let (conn, dir) = (memory(), state());
    let mut board = comment_board(comment.clone());
    board
        .expect_edit_comment()
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    MovedWords {
        up: WordsUp {
            board: &board,
            conn: &conn,
            state_dir: &dir,
        },
        key: "ABC-12",
        moved: true,
    }
    .line(&differs(), &done)
    .unwrap();
    assert!(!Words::qa_settled(&conn, &story));

    let (conn, dir) = (memory(), state());
    let mut board = comment_board(comment);
    board
        .expect_edit_comment()
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let qa = Given::Said(Words::parse("#### For QA\nYes: open the cart.", None).unwrap());
    MovedWords {
        up: WordsUp {
            board: &board,
            conn: &conn,
            state_dir: &dir,
        },
        key: "ABC-12",
        moved: true,
    }
    .line(&qa, &done)
    .unwrap();
    assert!(Words::qa_settled(&conn, &story));
}
