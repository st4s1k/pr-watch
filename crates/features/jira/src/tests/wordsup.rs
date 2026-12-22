use std::sync::{Arc, Mutex};

use prw_core::filelock::FileLock;
use prw_core::jira::ticket::{Comment, Person};
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::testhelp::TestDb;

use super::*;
use crate::docs::{board_reading, board_with, doc, heading, memory, paragraph, state};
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
    assert!(Words::read(&conn, &story()).unwrap().is_empty());
    assert!(Words::qa_settled(&conn, &story()).unwrap());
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
    assert_eq!(Words::read(&conn, &story()).unwrap(), words());
    assert!(!Words::qa_settled(&conn, &story()).unwrap());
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
    assert_eq!(Words::read(&conn, &story()).unwrap(), words());
    assert!(!Words::qa_settled(&conn, &story()).unwrap());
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
    assert_eq!(Words::read(&conn, &story()).unwrap(), words());
}

fn answering(answers: Vec<Result<(), Fail>>) -> (MockTicketBoard, Arc<Mutex<Vec<String>>>) {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let bodies = Arc::clone(&sent);
    let mut answers = answers.into_iter();
    let mut board = board_with(vec![status()]);
    board.expect_edit_comment().returning(move |_, _, body| {
        bodies.lock().unwrap().push(format!("{body:?}"));
        answers
            .next()
            .expect("one more write")
            .map(|()| Comment::default())
    });
    (board, sent)
}

fn refusal() -> Fail {
    Fail::Failed {
        status: Some(400),
        line: "HTTP 400: INVALID_INPUT".into(),
    }
}

fn summary() -> Words {
    Words::parse("#### Summary\nThe cart opens.", None).unwrap()
}

#[test]
fn words_jira_refuses_are_answered_as_refused_and_stay_kept() {
    let (conn, state_dir) = (memory(), state());
    let (board, _) = answering(vec![Err(refusal())]);
    let said = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    }
    .give(&story(), &words())
    .unwrap();
    assert_eq!(
        said,
        "Jira refused these words: HTTP 400: INVALID_INPUT. Give them again with other words: they are not sent again as they are"
    );
    assert_eq!(Words::read(&conn, &story()).unwrap(), words());
}

#[test]
fn new_words_take_the_place_of_refused_ones() {
    let (conn, state_dir) = (memory(), state());
    let (board, sent) = answering(vec![Err(refusal()), Ok(())]);
    let up = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    };
    up.give(&story(), &words()).unwrap();
    let said = up.give(&story(), &summary()).unwrap();
    assert_eq!(
        said,
        "status comment: https://j.test/browse/ABC-12?focusedCommentId=5\nThey take the place of the earlier words Jira refused: For QA"
    );
    let sent = sent.lock().unwrap();
    assert!(sent[1].contains("The cart opens."), "{}", sent[1]);
    assert!(!sent[1].contains("Yes: open the cart."), "{}", sent[1]);
    assert_eq!(kept_notes(&conn), Vec::<String>::new());
}

#[test]
fn words_given_after_a_refusal_wait_as_new_ones_when_jira_is_down() {
    let (conn, state_dir) = (memory(), state());
    let down = Fail::Failed {
        status: Some(500),
        line: "Jira is down".into(),
    };
    let (board, _) = answering(vec![Err(refusal()), Err(down)]);
    let up = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    };
    up.give(&story(), &words()).unwrap();
    let said = up.give(&story(), &words()).unwrap();
    assert!(said.contains("the next check puts them in"), "{said}");
    assert_eq!(kept_notes(&conn), ["ABC-12 words"]);
}

#[test]
fn a_read_jira_refuses_is_not_a_refusal_of_the_words() {
    let (conn, state_dir) = (memory(), state());
    let board = board_reading(Err(refusal()));
    let said = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    }
    .give(&story(), &words())
    .unwrap();
    assert!(said.contains("the next check puts them in"), "{said}");
    assert_eq!(kept_notes(&conn), ["ABC-12 words"]);
}

#[test]
fn words_that_only_wait_are_kept_together_with_the_next_ones() {
    let (conn, state_dir) = (memory(), state());
    let board = board_with(Vec::new());
    let up = WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    };
    up.give(&story(), &words()).unwrap();
    let said = up.give(&story(), &summary()).unwrap();
    assert!(!said.contains("take the place"), "{said}");
    let kept = format!("{:?}", Words::read(&conn, &story()).unwrap());
    assert!(
        kept.contains("Yes: open the cart.") && kept.contains("The cart opens."),
        "{kept}"
    );
}

fn kept_notes(conn: &Db) -> Vec<String> {
    prw_store::keep::Keep::on(conn)
        .notes(crate::STORY_LINES)
        .unwrap()
        .into_iter()
        .map(|(key, _)| key)
        .filter(|key| key != "ABC-12 qa")
        .collect()
}
