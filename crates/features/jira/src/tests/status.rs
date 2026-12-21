use mockall::predicate::eq;
use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::keep;
use prw_types::TicketKey;
use serde_json::json;

use super::*;
use crate::docs::{as_me, board_with, doc, heading, kept, memory, paragraph, state};

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn board(story: &'static str) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    as_me(&mut board);
    board.expect_comments().with(eq(tk(story))).returning(|_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "91",
            "author": {"accountId": "me-id"},
            "body": doc(&[heading("Status"), paragraph("old")]),
        }))])
    });
    board.expect_site().returning(|| "https://jira.test".into());
    board
}

#[test]
fn the_status_comment_is_edited_once_and_kept_as_pr_watchs_own() {
    let mut board = board("PRJ-1");
    board
        .expect_edit_comment()
        .with(
            eq(tk("PRJ-1")),
            eq("91"),
            eq(RichText::from(doc(&[paragraph("new")]))),
        )
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let conn = memory();
    let dir = state();
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    let said = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();
    assert_eq!(
        said,
        "200 91 https://jira.test/browse/PRJ-1?focusedCommentId=91\n"
    );
    assert_eq!(kept(&conn), ["PRJ-1 91"]);
}

#[test]
fn a_subtask_edits_its_story_and_a_task_under_an_epic_its_own() {
    let conn = memory();
    let dir = state();
    let rows = json!({"rows": [
        {"key": "PRJ-2", "subtask": true, "parent": {"key": "PRJ-1"}},
        {"key": "PRJ-6", "subtask": false, "parent": {"key": "PRJ-4"}},
    ], "family": []});
    keep::Keep::on(&conn)
        .serve_put("tickets-read", &rows.to_string())
        .unwrap();
    for (key, story) in [("PRJ-2", "PRJ-1"), ("PRJ-6", "PRJ-6")] {
        let mut board = board(story);
        board
            .expect_edit_comment()
            .times(1)
            .returning(|_, _, _| Ok(Comment::default()));
        let status = Status {
            board: &board,
            conn: &conn,
            state_dir: &dir,
            dry_run: false,
        };
        status.edit(key, |_| Ok(vec![paragraph("new")])).unwrap();
    }
}

#[test]
fn a_dry_run_shows_the_document_and_sends_nothing() {
    let board = board("PRJ-1");
    let conn = memory();
    let dir = state();
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: true,
    };
    let said = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&said).unwrap(),
        doc(&[paragraph("new")])
    );
    assert_eq!(kept(&conn), Vec::<String>::new());
}

#[test]
fn a_story_with_no_status_comment_refuses_and_sends_nothing() {
    let board = board_with(Vec::new());
    let conn = memory();
    let dir = state();
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    let refused = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap_err();
    assert_eq!(refused.code, 1);
    assert!(refused.line.contains("status comment"), "{}", refused.line);
}

#[test]
fn an_edit_waits_while_another_holds_the_comment_lock_and_a_dry_run_does_not() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let dir = state();
    let held = prw_core::filelock::FileLock::wait(&dir.comment_lock()).unwrap();

    let quiet = board("PRJ-1");
    let conn = memory();
    let status = Status {
        board: &quiet,
        conn: &conn,
        state_dir: &dir,
        dry_run: true,
    };
    status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();

    let done = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&done);
    let moved = dir.clone();
    let writer = std::thread::spawn(move || {
        let mut board = board("PRJ-1");
        board
            .expect_edit_comment()
            .times(1)
            .returning(|_, _, _| Ok(Comment::default()));
        let conn = memory();
        let dir = moved;
        let status = Status {
            board: &board,
            conn: &conn,
            state_dir: &dir,
            dry_run: false,
        };
        status
            .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
            .unwrap();
        seen.store(true, Ordering::SeqCst);
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !done.load(Ordering::SeqCst),
        "the edit went ahead of the lock"
    );
    drop(held);
    writer.join().unwrap();
    assert!(done.load(Ordering::SeqCst));
}

#[test]
fn a_change_that_leaves_the_comment_as_it_is_sends_nothing() {
    let mut board = board("PRJ-1");
    board.expect_edit_comment().times(0);
    let (conn, dir) = (memory(), state());
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    let said = status
        .sent("PRJ-1", |_| Ok(vec![heading("Status"), paragraph("old")]))
        .unwrap();
    assert_eq!(said.as_deref(), Some("PRJ-1 91"));
}

#[test]
fn a_change_that_alters_the_comment_sends_it_once() {
    let mut board = board("PRJ-1");
    board
        .expect_edit_comment()
        .with(
            eq(tk("PRJ-1")),
            eq("91"),
            eq(RichText::from(doc(&[heading("Status"), paragraph("new")]))),
        )
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let (conn, dir) = (memory(), state());
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    let said = status
        .sent("PRJ-1", |_| Ok(vec![heading("Status"), paragraph("new")]))
        .unwrap();
    assert_eq!(said.as_deref(), Some("PRJ-1 91"));
}

fn by(account: Option<&str>, id: &str, nodes: &[Value]) -> Comment {
    let mut raw = json!({"id": id, "body": doc(nodes)});
    if let Some(account) = account {
        raw["author"] = json!({"accountId": account});
    }
    Comment::from_rest(&raw)
}

fn teammates() -> Comment {
    by(
        Some("other-id"),
        "95",
        &[paragraph("Status update: on staging")],
    )
}

fn mine() -> Comment {
    by(Some("me-id"), "91", &[heading("Status"), paragraph("old")])
}

#[test]
fn a_newer_status_comment_by_a_teammate_is_passed_over_for_yours() {
    let mut board = board_with(vec![teammates(), mine()]);
    board
        .expect_edit_comment()
        .with(
            eq(tk("PRJ-1")),
            eq("91"),
            eq(RichText::from(doc(&[paragraph("new")]))),
        )
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let (conn, dir) = (memory(), state());
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();
    assert_eq!(kept(&conn), ["PRJ-1 91"]);
}

#[test]
fn only_a_teammates_status_comment_refuses_and_sends_nothing() {
    let mut board = board_with(vec![teammates()]);
    board.expect_edit_comment().times(0);
    let (conn, dir) = (memory(), state());
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    let refused = status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap_err();
    assert_eq!(refused.code, 1);
    assert_eq!(
        refused.line,
        "PRJ-1 has no status comment yet: post it with `ticket-workflow jira comment` first"
    );
    assert_eq!(kept(&conn), Vec::<String>::new());
}

#[test]
fn a_status_comment_kept_as_pr_watchs_own_is_picked_without_an_author() {
    let mut board = board_with(vec![by(None, "91", &[heading("Status"), paragraph("old")])]);
    board
        .expect_edit_comment()
        .with(
            eq(tk("PRJ-1")),
            eq("91"),
            eq(RichText::from(doc(&[paragraph("new")]))),
        )
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    let (conn, dir) = (memory(), state());
    Writer::keep(&conn, "PRJ-1 91").unwrap();
    let status = Status {
        board: &board,
        conn: &conn,
        state_dir: &dir,
        dry_run: false,
    };
    status
        .edit("PRJ-1", |_| Ok(vec![paragraph("new")]))
        .unwrap();
}
