use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use prw_core::jira::ticket::Comment;
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::MergedLines;

static RUN: AtomicU32 = AtomicU32::new(0);
const NOW: i64 = 1_762_944_000;

fn world(name: &str) -> (StateDir, Db) {
    let dir = std::env::temp_dir().join(format!(
        "prw-mergedlines-{}-{}-{name}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn block(kind: &str, text: &str) -> Value {
    json!({"type": kind, "content": [{"type": "text", "text": text}]})
}

fn list(items: &[&str]) -> Value {
    let item = |text: &&str| json!({"type": "listItem", "content": [block("paragraph", text)]});
    json!({"type": "bulletList", "content": items.iter().map(item).collect::<Vec<_>>()})
}

fn content(waiting: &[&str], kept: &[&str]) -> Vec<Value> {
    let table = json!({"type": "table", "content": [{"type": "tableRow", "content": [
        {"type": "tableCell", "content": [block("paragraph", "PRJ-2 orders #167")]}]}]});
    let mut nodes = vec![
        block("heading", "Status"),
        block("heading", "Pull requests"),
        table,
        block("heading", "Waiting on"),
    ];
    nodes.push(if waiting.is_empty() {
        block("paragraph", "Nothing.")
    } else {
        list(waiting)
    });
    nodes.push(block("heading", "Not changed"));
    nodes.push(if kept.is_empty() {
        block("paragraph", "Nothing.")
    } else {
        list(kept)
    });
    nodes
}

fn comments(nodes: &[Value]) -> Vec<Comment> {
    vec![Comment::from_rest(&json!({
        "id": "5",
        "created": "2026-10-28T09:00:00.000+0000",
        "author": {"displayName": "Me"},
        "body": {"type": "doc", "version": 1, "content": nodes}
    }))]
}

fn original() -> Vec<Comment> {
    comments(&content(
        &["PRJ-2 adds the route, in progress"],
        &["PRJ-3 adds it", "PRJ-2 leaves the old path"],
    ))
}

fn read(family: &[Value]) -> Value {
    json!({
        "rows": [
            {"key": "PRJ-1", "status": "In Progress", "category": "indeterminate", "subtask": false, "mine": true},
            {"key": "PRJ-2", "status": "In Progress", "category": "indeterminate", "subtask": true, "mine": true, "parent": {"key": "PRJ-1"}},
            {"key": "PRJ-3", "status": "In Progress", "category": "indeterminate", "subtask": true, "mine": true, "parent": {"key": "PRJ-1"}},
        ],
        "family": family,
    })
}

fn set_prs(conn: &Db, states: &[(u32, &str, bool)]) {
    conn.write(|tx| tx.exec("DELETE FROM pictures WHERE tbl = ?1", [PR]))
        .unwrap();
    conn.write(|tx| tx.exec("DELETE FROM states WHERE tbl = ?1", [PR]))
        .unwrap();
    for (number, key, merged) in states {
        let pr_key = format!("orders#{number}");
        let picture = Picture {
            mine: true,
            ticket: key.parse().ok(),
            merged: *merged,
            ..Picture::default()
        };
        keep::Keep::on(conn)
            .put_picture(PR, &pr_key, NOW, &serde_json::to_string(&picture).unwrap())
            .unwrap();
        let state = if *merged { "merged" } else { "open" };
        conn.write(|tx| tx.exec(
            "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', 'test')",
            prw_store::store::params![PR, pr_key, state, NOW - 60],
        ))
        .unwrap();
    }
}

#[test]
fn a_subtasks_merge_takes_its_lines_and_leaves_the_others() {
    let (state_dir, conn) = world("takes");
    let data = read(&[]);
    let runner = MergedLines {
        state_dir: &state_dir,
        now: NOW,
    };

    set_prs(&conn, &[(167, "PRJ-2", false), (168, "PRJ-3", false)]);
    let mut none = MockTicketBoard::new();
    none.expect_edit_comment().times(0);
    runner.follow(&conn, &none, &data);

    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
    let seen = Arc::new(Mutex::new(Vec::<Value>::new()));
    let seen_one = Arc::clone(&seen);
    let mut first = MockTicketBoard::new();
    first.expect_site().returning(|| "https://jira.test".into());
    first.expect_comments().returning(|_| Ok(original()));
    first
        .expect_edit_comment()
        .times(1)
        .returning(move |key, id, body| {
            assert_eq!(key.as_str(), "PRJ-1");
            assert_eq!(id, "5");
            seen_one.lock().unwrap().push(body["content"].clone());
            Ok(Comment::default())
        });
    runner.follow(&conn, &first, &data);
    assert_eq!(
        *seen.lock().unwrap(),
        vec![json!(content(&[], &["PRJ-3 adds it"]))]
    );

    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", true)]);
    let seen_two = Arc::clone(&seen);
    let after_first = comments(&content(&[], &["PRJ-3 adds it"]));
    let mut second = MockTicketBoard::new();
    second
        .expect_site()
        .returning(|| "https://jira.test".into());
    second
        .expect_comments()
        .returning(move |_| Ok(after_first.clone()));
    second
        .expect_edit_comment()
        .times(1)
        .returning(move |_, _, body| {
            seen_two.lock().unwrap().push(body["content"].clone());
            Ok(Comment::default())
        });
    runner.follow(&conn, &second, &data);
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert_eq!(seen.lock().unwrap()[1], json!(content(&[], &[])));

    let mut third = MockTicketBoard::new();
    third.expect_edit_comment().times(0);
    runner.follow(&conn, &third, &data);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_subtask_with_a_second_pr_open_changes_nothing() {
    let (state_dir, conn) = world("second-open");
    set_prs(
        &conn,
        &[
            (167, "PRJ-2", true),
            (169, "PRJ-2", false),
            (168, "PRJ-3", false),
        ],
    );
    let mut board = MockTicketBoard::new();
    board.expect_edit_comment().times(0);
    MergedLines {
        state_dir: &state_dir,
        now: NOW,
    }
    .follow(&conn, &board, &read(&[]));
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_line_naming_two_subtasks_goes_at_the_second_merge() {
    let (state_dir, conn) = world("two-named");
    let data = read(&[]);
    let both = comments(&content(&["PRJ-2 and PRJ-3 need the route"], &[]));
    let runner = MergedLines {
        state_dir: &state_dir,
        now: NOW,
    };

    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
    let both_one = both.clone();
    let mut first = MockTicketBoard::new();
    first
        .expect_comments()
        .returning(move |_| Ok(both_one.clone()));
    first.expect_edit_comment().times(0);
    runner.follow(&conn, &first, &data);

    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", true)]);
    let mut second = MockTicketBoard::new();
    second
        .expect_site()
        .returning(|| "https://jira.test".into());
    second
        .expect_comments()
        .returning(move |_| Ok(both.clone()));
    second
        .expect_edit_comment()
        .times(1)
        .withf(|_, _, body| body["content"] == json!(content(&[], &[])))
        .returning(|_, _, _| Ok(Comment::default()));
    runner.follow(&conn, &second, &data);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_story_with_no_status_comment_gets_no_write_and_no_error() {
    let (state_dir, conn) = world("no-comment");
    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_edit_comment().times(0);
    MergedLines {
        state_dir: &state_dir,
        now: NOW,
    }
    .follow(&conn, &board, &read(&[]));
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_failed_write_is_one_error_and_tried_again() {
    let (state_dir, conn) = world("retry");
    let data = read(&[]);
    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
    let runner = MergedLines {
        state_dir: &state_dir,
        now: NOW,
    };

    let mut failing = MockTicketBoard::new();
    failing.expect_comments().returning(|_| Ok(original()));
    failing.expect_edit_comment().times(1).returning(|_, _, _| {
        Err(Fail::Failed {
            status: Some(500),
            line: "boom".into(),
        })
    });
    runner.follow(&conn, &failing, &data);
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);

    let mut good = MockTicketBoard::new();
    good.expect_site().returning(|| "https://jira.test".into());
    good.expect_comments().returning(|_| Ok(original()));
    good.expect_edit_comment()
        .times(1)
        .returning(|_, _, _| Ok(Comment::default()));
    runner.follow(&conn, &good, &data);
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_failed_write_that_is_no_longer_tried_leaves_errors() {
    let (state_dir, conn) = world("cleared-error");
    let data = read(&[]);
    let runner = MergedLines {
        state_dir: &state_dir,
        now: NOW,
    };

    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
    let mut failing = MockTicketBoard::new();
    failing.expect_comments().returning(|_| Ok(original()));
    failing.expect_edit_comment().times(1).returning(|_, _, _| {
        Err(Fail::Failed {
            status: Some(500),
            line: "boom".into(),
        })
    });
    runner.follow(&conn, &failing, &data);
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);

    set_prs(&conn, &[(167, "PRJ-2", false), (168, "PRJ-3", false)]);
    let mut none = MockTicketBoard::new();
    none.expect_edit_comment().times(0);
    runner.follow(&conn, &none, &data);
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_line_naming_a_subtask_of_someone_else_still_open_stays() {
    let (state_dir, conn) = world("other-open");
    let theirs = json!({
        "key": "PRJ-4",
        "status": "In Progress",
        "category": "indeterminate",
        "subtask": true,
        "mine": false,
        "parent": {"key": "PRJ-1"},
    });
    set_prs(&conn, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
    let note = comments(&content(&["PRJ-2 waits for PRJ-4"], &[]));
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(move |_| Ok(note.clone()));
    board.expect_edit_comment().times(0);
    MergedLines {
        state_dir: &state_dir,
        now: NOW,
    }
    .follow(&conn, &board, &read(&[theirs]));
    let _ = fs::remove_dir_all(&state_dir);
}
