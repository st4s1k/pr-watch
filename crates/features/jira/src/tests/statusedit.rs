use mockall::predicate::eq;
use prw_core::filelock::FileLock;
use prw_core::jira::ticket::{Comment, Person};
use prw_core::jira::Fail;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::Value;

use super::*;
use crate::docs::{doc, heading, kept, memory, paragraph, state};
use crate::unwritten::Cause;

fn story() -> TicketKey {
    "PRJ-1".parse().unwrap()
}

fn status_by(who: &str, id: &str, said: &str) -> Comment {
    Comment {
        id: id.into(),
        author: Person {
            account_id: who.parse().ok(),
            ..Person::default()
        },
        body: doc(&[heading("Status"), paragraph(said)]),
        ..Comment::default()
    }
}

fn board_of(comments: Vec<Comment>) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .with(eq(story()))
        .returning(move |_| Ok(comments.clone()));
    board
}

fn change() -> impl FnOnce(&[Value]) -> Option<Vec<Value>> {
    |_| Some(vec![paragraph("new")])
}

#[test]
fn the_own_status_comment_is_edited_quietly_and_a_teammates_newer_one_is_left() {
    let mut board = board_of(vec![
        status_by("ana-id", "92", "hers"),
        status_by("me-id", "91", "mine"),
    ]);
    board
        .expect_edit_comment_quietly()
        .with(
            eq(story()),
            eq("91"),
            eq(RichText::from(doc(&[paragraph("new")]))),
        )
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let (conn, dir) = (memory(), state());
    let seen = std::cell::RefCell::new(Vec::new());
    let drawn = StatusEdit {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    }
    .draw(
        &story(),
        "me-id",
        |nodes| {
            seen.borrow_mut().extend(nodes.iter().cloned());
            Some(vec![paragraph("new")])
        },
        || None,
    );
    assert_eq!(drawn.unwrap(), Drawn::Edited);
    assert_eq!(seen.borrow().len(), 2);
    assert_eq!(seen.borrow()[1], paragraph("mine"));
    assert_eq!(kept(&conn), ["PRJ-1 91"]);
}

#[test]
fn nothing_to_change_and_no_comment_of_yours_write_nothing() {
    let (conn, dir) = (memory(), state());
    let same = board_of(vec![status_by("me-id", "91", "mine")]);
    let edit = StatusEdit {
        board: &same,
        conn: &conn,
        state_dir: &dir,
    };
    assert_eq!(
        edit.draw(&story(), "me-id", |_| None, || None).unwrap(),
        Drawn::Same
    );
    let hers = board_of(vec![status_by("ana-id", "92", "hers")]);
    let edit = StatusEdit {
        board: &hers,
        conn: &conn,
        state_dir: &dir,
    };
    assert_eq!(
        edit.draw(
            &story(),
            "me-id",
            |_| panic!("no comment to change"),
            || panic!("a teammate wrote the status comment")
        )
        .unwrap(),
        Drawn::NoComment
    );
    assert_eq!(kept(&conn), Vec::<String>::new());
}

#[test]
fn a_held_lock_makes_it_busy_without_a_call_to_jira() {
    let (conn, dir) = (memory(), state());
    let held = FileLock::wait(&dir.comment_lock()).unwrap();
    let board = MockTicketBoard::new();
    let drawn = StatusEdit {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    }
    .draw(&story(), "me-id", change(), || None);
    assert_eq!(drawn.unwrap(), Drawn::Busy);
    drop(held);
}

#[test]
fn a_failed_write_comes_back_and_keeps_no_note() {
    let mut board = board_of(vec![status_by("me-id", "91", "mine")]);
    board
        .expect_edit_comment_quietly()
        .returning(|_, _, _| Err(Fail::Refused("403".into())));
    let (conn, dir) = (memory(), state());
    let drawn = StatusEdit {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    }
    .draw(&story(), "me-id", change(), || None);
    assert!(matches!(
        drawn,
        Err(Unwritten {
            cause: Cause::LoginRefused,
            ..
        })
    ));
    assert_eq!(kept(&conn), Vec::<String>::new());
}

#[test]
fn a_missing_comment_is_posted_under_the_lock_and_kept_as_own() {
    let mut board = board_of(vec![Comment {
        body: doc(&[paragraph("Status of this?")]),
        ..status_by("ana-id", "90", "")
    }]);
    board
        .expect_add_comment()
        .with(
            eq(story()),
            eq(RichText::from(doc(&[heading("Status")]))),
            eq(None),
        )
        .times(1)
        .returning(|_, _, _| {
            Ok(Comment {
                id: "93".into(),
                ..Comment::default()
            })
        });
    let (conn, dir) = (memory(), state());
    let drawn = StatusEdit {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    }
    .draw(
        &story(),
        "me-id",
        |_| panic!("no comment to change"),
        || Some(vec![heading("Status")]),
    );
    assert_eq!(drawn.unwrap(), Drawn::Posted);
    assert_eq!(kept(&conn), ["PRJ-1 93"]);
}

#[test]
fn a_status_comment_written_as_plain_text_gets_no_second_one() {
    let (conn, dir) = (memory(), state());
    let plain = Comment {
        body: doc(&[paragraph("Status: built. Can QA test it: No.")]),
        ..status_by("me-id", "91", "")
    };
    let board = board_of(vec![plain]);
    let drawn = StatusEdit {
        board: &board,
        conn: &conn,
        state_dir: &dir,
    }
    .draw(
        &story(),
        "me-id",
        |_| panic!("its lines are not PR Watch's"),
        || panic!("the story has a status comment"),
    );
    assert_eq!(drawn.unwrap(), Drawn::NoComment);
}
