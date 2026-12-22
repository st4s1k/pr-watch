use prw_core::filelock::FileLock;
use prw_core::jira::ticket::{Comment, Person};
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::testhelp::TestDb;

use super::*;
use crate::docs::{board_with, doc, heading, memory, paragraph, state};
use crate::words::STORY_LINES;

fn story() -> TicketKey {
    "ABC-12".parse().unwrap()
}

fn words() -> Words {
    Words::parse("Yes: open the cart.", Some("For QA")).unwrap()
}

fn status() -> Comment {
    Comment {
        id: "5".into(),
        author: Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        },
        body: doc(&[
            heading("Status"),
            heading("For QA"),
            paragraph("No: not yet"),
        ]),
        ..Comment::default()
    }
}

#[test]
fn words_go_up_once_and_are_then_gone() {
    let (conn, state_dir) = (memory(), state());
    let mut board = board_with(vec![status()]);
    board
        .expect_edit_comment()
        .withf(|key, id, body| {
            key.as_str() == "ABC-12"
                && id == "5"
                && format!("{body:?}").contains("Yes: open the cart.")
        })
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let up = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    };
    assert_eq!(
        up.give(&story(), &words()).unwrap(),
        "status comment: https://j.test/browse/ABC-12?focusedCommentId=5"
    );
    assert!(Words::kept(&conn, &story()).is_empty());
    assert!(Words::qa_settled(&conn, &story()));
    assert_eq!(up.try_put(&story(), "me-id").unwrap(), None);
}

#[test]
fn words_wait_while_no_comment_exists() {
    let (conn, state_dir) = (memory(), state());
    let board = board_with(Vec::new());
    let said = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    }
    .give(&story(), &words())
    .unwrap();
    assert!(said.contains("the words wait"), "{said}");
    assert_eq!(Words::kept(&conn, &story()), words());
    assert!(!Words::qa_settled(&conn, &story()));
}

#[test]
fn words_that_cannot_be_read_are_an_error_and_not_a_missing_comment() {
    let (conn, state_dir) = (memory(), state());
    let board = board_with(vec![status()]);
    words().keep(&conn, &story()).unwrap();
    TestDb::hide_note(&conn, STORY_LINES, "ABC-12 words").unwrap();
    let put = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    }
    .try_put(&story(), "me-id");
    assert!(put.is_err(), "{put:?}");
}

#[test]
fn a_failed_put_keeps_the_words() {
    let (conn, state_dir) = (memory(), state());
    let mut board = board_with(vec![status()]);
    board.expect_edit_comment().times(1).returning(|_, _, _| {
        Err(Fail::Failed {
            status: Some(500),
            line: "Jira is down".into(),
        })
    });
    let said = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    }
    .give(&story(), &words())
    .unwrap();
    assert!(
        said.contains("the next check puts them in") && said.contains("Jira is down"),
        "{said}"
    );
    assert_eq!(Words::kept(&conn, &story()), words());
    assert!(!Words::qa_settled(&conn, &story()));
}

#[test]
fn a_check_leaves_the_words_while_another_writer_has_the_turn() {
    let (conn, state_dir) = (memory(), state());
    words().keep(&conn, &story()).unwrap();
    let board = MockTicketBoard::new();
    let _turn = FileLock::wait(&state_dir.comment_lock()).unwrap();
    let up = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    };
    assert_eq!(up.try_put(&story(), "me-id").unwrap(), None);
    assert_eq!(Words::kept(&conn, &story()), words());
}
