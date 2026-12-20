use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use prw_core::jira::adf;
use prw_core::jira::ticket::Comment;
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_errors::Record;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::StoryFollow;
use crate::keptlines::KeptLines;
use crate::read::Read;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(finish: bool) -> (StateDir, Db) {
    let dir = std::env::temp_dir().join(format!(
        "prw-storyfollow-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}],
            "tickets": {"finish_in_jira": finish}})
        .to_string(),
    )
    .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn lone(key: &str, mine: bool, category: &str, updated: &str) -> Value {
    json!({"key": key, "title": format!("Title of {key}"), "url": format!("https://j.test/browse/{key}"),
        "status": "In Progress", "category": category, "subtask": false, "mine": mine, "assignee": "Me",
        "updated": updated})
}

fn read(conn: &mut Db, rows: &[Value]) -> Value {
    let mut data = json!({"site": "https://j.test", "meId": "me-id", "family": [], "rows": rows});
    data["at"] = json!("2026-11-16T09:00:00Z");
    Read::keep(conn, &data);
    data
}

fn pull(conn: &Db, number: u64, ticket: &str, merged: bool) {
    let key = format!("shop#{number}");
    let picture = Picture {
        key: key.clone(),
        mine: true,
        ticket: ticket.parse().ok(),
        merged,
        closed: merged,
        merged_at: if merged {
            "2026-11-16T08:00:00Z".into()
        } else {
            String::new()
        },
        merge_commit: if merged {
            "6cb88fb0123456".parse().ok()
        } else {
            None
        },
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(
            PR,
            &key,
            1_000_000,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
}

fn status_with(ticket: &str, number: u64, state: &str, who: &str, waiting: &str) -> Comment {
    let markdown = format!("## Status\n## Pull requests\n| Subtask | What | Pull request | State |\n|---|---|---|---|\n| {ticket} | Adds it | [shop#{number}](https://github.com/acme/shop/pull/{number}) | {state} |\n## Waiting on\n{waiting}\n## Not changed\nNothing.");
    Comment::from_rest(
        &json!({"id": "5", "created": "2026-11-16T09:00:00.000+0000",
        "author": {"accountId": who, "displayName": "Me"}, "body": adf::to_adf(&markdown)}),
    )
}

fn status_of(ticket: &str, number: u64, state: &str, who: &str) -> Comment {
    let waiting = format!("- Review of shop#{number}.");
    status_with(ticket, number, state, who, &waiting)
}

fn repos() -> HashMap<String, Vec<String>> {
    HashMap::from([("shop".to_string(), Vec::new())])
}

fn merged_story(conn: &mut Db, key: &str, number: u64) -> Value {
    pull(conn, number, key, true);
    read(conn, &[lone(key, true, "indeterminate", "t1")])
}

fn follow(state_dir: &StateDir, conn: &Db, board: &MockTicketBoard, data: &Value) -> Vec<String> {
    StoryFollow { state_dir }.follow(conn, board, data, Some(&repos()))
}

fn board_with(comment: Comment, writes: usize) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .times(1)
        .returning(move |_| Ok(vec![comment.clone()]));
    board
        .expect_edit_comment_quietly()
        .times(writes)
        .returning(|_, _, _| Ok(Comment::default()));
    board
}

#[test]
fn a_story_is_edited_quietly_once_and_then_costs_no_call_until_it_changes() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let board = board_with(status_of("ABC-12", 7, "Open", "me-id"), 1);
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(said, ["ABC-12: its status comment was brought up to date"]);
    let kept = KeptLines::read(&conn, "ABC-12").unwrap();
    assert_eq!(kept.updated, "t1");
    assert_eq!(kept.facts.pulls.len(), 1);
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn an_updated_story_is_read_and_written_only_when_a_fact_is_wrong() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let right = status_with("ABC-12", 7, "Merged (`6cb88fb`)", "me-id", "Nothing.");
    let board = board_with(right.clone(), 0);
    let first = follow(&state_dir, &conn, &board, &data);
    assert!(first.is_empty(), "{first:?}");
    let moved = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    let board = board_with(right, 0);
    assert_eq!(
        follow(&state_dir, &conn, &board, &moved),
        Vec::<String>::new()
    );
    assert_eq!(KeptLines::read(&conn, "ABC-12").unwrap().updated, "t2");
}

#[test]
fn a_failed_write_is_one_error_and_no_note_and_the_next_check_tries_again_and_recovers() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .returning(|_| Ok(vec![status_of("ABC-12", 7, "Open", "me-id")]));
    board
        .expect_edit_comment_quietly()
        .times(1)
        .returning(|_, _, _| {
            Err(Fail::Failed {
                status: Some(500),
                line: "down".into(),
            })
        });
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(
        said,
        ["ABC-12: its status comment was not brought up to date"]
    );
    assert!(KeptLines::read(&conn, "ABC-12").is_none());
    let open = |conn: &Db| {
        Record::list(conn, false)
            .unwrap()
            .into_iter()
            .filter(|one| one.source == "story-comment:ABC-12" && !one.resolved())
            .count()
    };
    assert_eq!(open(&conn), 1);
    let board = board_with(status_of("ABC-12", 7, "Open", "me-id"), 1);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(open(&conn), 0);
    assert!(KeptLines::read(&conn, "ABC-12").is_some());
}

#[test]
fn no_call_is_made_for_a_story_that_is_not_to_be_drawn() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-12", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t1"),
            lone("ABC-20", true, "done", "t1"),
            json!({"key": "ABC-31", "title": "Sub", "url": "https://j.test/browse/ABC-31",
                "status": "Open", "category": "new", "subtask": true, "mine": true,
                "assignee": "Me", "updated": "t1",
                "parent": {"key": "ABC-30", "title": "A teammate's story"}}),
        ],
    );
    let board = board_with(status_of("ABC-12", 7, "Open", "me-id"), 1);
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(said.len(), 1, "{said:?}");
}

#[test]
fn another_ones_status_comment_is_left_and_no_comment_of_yours_keeps_a_note_and_no_write() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let board = board_with(status_of("ABC-12", 7, "Open", "ana-id"), 0);
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        Vec::<String>::new()
    );
    assert!(KeptLines::read(&conn, "ABC-12").is_some());
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_story_with_an_open_pull_of_a_repo_not_read_this_round_is_not_drawn() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-12", false);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    let board = MockTicketBoard::new();
    for read_repos in [None, Some(HashMap::new())] {
        let said = StoryFollow {
            state_dir: &state_dir,
        }
        .follow(&conn, &board, &data, read_repos.as_ref());
        assert_eq!(said, Vec::<String>::new());
    }
    assert!(KeptLines::read(&conn, "ABC-12").is_none());
}

#[test]
fn with_finish_in_jira_off_nothing_is_drawn() {
    let (state_dir, mut conn) = world(false);
    let data = merged_story(&mut conn, "ABC-12", 7);
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_busy_comment_lock_means_no_call_and_no_note() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let held = prw_core::filelock::FileLock::wait(&state_dir.comment_lock()).unwrap();
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
    assert!(KeptLines::read(&conn, "ABC-12").is_none());
    drop(held);
}

#[test]
fn twelve_changed_stories_are_ten_now_and_two_at_the_next_check() {
    let keys: Vec<String> = (10..22).map(|n| format!("ABC-{n}")).collect();
    let (state_dir, mut conn) = world(true);
    let rows: Vec<Value> = keys
        .iter()
        .map(|key| lone(key, true, "indeterminate", "t1"))
        .collect();
    for (at, key) in keys.iter().enumerate() {
        pull(&conn, 100 + at as u64, key, true);
    }
    let data = read(&mut conn, &rows);
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .returning(|key| Ok(vec![status_of(&key.to_string(), 1, "Open", "me-id")]));
    board
        .expect_edit_comment_quietly()
        .returning(|_, _, _| Ok(Comment::default()));
    assert_eq!(follow(&state_dir, &conn, &board, &data).len(), 10);
    assert_eq!(follow(&state_dir, &conn, &board, &data).len(), 2);
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_refused_login_ends_the_round_after_the_first_story() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-12", true);
    pull(&conn, 8, "ABC-13", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t1"),
            lone("ABC-13", true, "indeterminate", "t1"),
        ],
    );
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .times(1)
        .returning(|_| Err(Fail::Refused("401".into())));
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(said.len(), 1, "{said:?}");
}

fn subtask(key: &str, mine: bool, category: &str, updated: &str) -> Value {
    let who = if mine { "Me" } else { "Ana" };
    json!({"key": key, "title": "Sub", "url": format!("https://j.test/browse/{key}"),
        "status": "In Progress", "category": category, "subtask": true, "mine": mine,
        "assignee": who, "updated": updated,
        "parent": {"key": "ABC-30", "title": "The story"}})
}

fn open_errors(conn: &Db) -> Vec<String> {
    Record::list(conn, false)
        .unwrap()
        .into_iter()
        .filter(|one| !one.resolved())
        .map(|one| one.source)
        .collect()
}

#[test]
fn every_open_story_of_yours_is_drawn_with_no_key_set() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-12", true);
    pull(&conn, 8, "ABC-31", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t1"),
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, "indeterminate", "t1"),
        ],
    );
    let mut board = MockTicketBoard::new();
    board.expect_comments().times(2).returning(|key| {
        Ok(vec![if key.as_str() == "ABC-12" {
            status_of("ABC-12", 7, "Open", "me-id")
        } else {
            status_of("ABC-31", 8, "Open", "me-id")
        }])
    });
    board
        .expect_edit_comment_quietly()
        .times(2)
        .returning(|_, _, _| Ok(Comment::default()));
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        [
            "ABC-12: its status comment was brought up to date",
            "ABC-30: its status comment was brought up to date"
        ]
    );
}

#[test]
fn with_finish_in_jira_off_a_merged_subtasks_lines_stay() {
    let (state_dir, mut conn) = world(false);
    pull(&conn, 7, "ABC-31", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, "done", "t1"),
        ],
    );
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_note_of_a_story_no_longer_open_is_swept() {
    let (state_dir, mut conn) = world(true);
    let notes = keep::Keep::on(&conn);
    for key in ["ABC-31", "ABC-40", "ABC-40 words", "ABC-12 words"] {
        notes.note_put("story-lines", key, "1").unwrap();
    }
    let data = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t1"),
            lone("ABC-40", true, "done", "t1"),
        ],
    );
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    follow(&state_dir, &conn, &board, &data);
    let left: Vec<String> = keep::Keep::on(&conn)
        .notes("story-lines")
        .unwrap()
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(left, ["ABC-12", "ABC-12 words"]);
}

#[test]
fn a_failed_write_that_is_no_longer_tried_leaves_errors() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| {
        Err(Fail::Failed {
            status: Some(500),
            line: "down".into(),
        })
    });
    follow(&state_dir, &conn, &board, &data);
    let mut old = prw_errors::Report::new("story-lines:ABC-31", "error", "an old record");
    old.detail = None;
    old.send(&state_dir);
    assert_eq!(open_errors(&conn).len(), 2);
    let closed = read(&mut conn, &[lone("ABC-12", true, "done", "t2")]);
    follow(&state_dir, &conn, &MockTicketBoard::new(), &closed);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn a_line_naming_a_subtask_of_someone_else_still_open_stays() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-31", true);
    let rows = |updated: &str| {
        [
            lone("ABC-30", true, "indeterminate", updated),
            subtask("ABC-31", true, "indeterminate", updated),
            subtask("ABC-32", false, "indeterminate", updated),
        ]
    };
    let data = read(&mut conn, &rows("t1"));
    let waiting = "- ABC-31 waits for ABC-32.";
    let said = status_with("ABC-31", 7, "Merged (`6cb88fb`)", "me-id", waiting);
    let board = board_with(said, 0);
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        Vec::<String>::new()
    );
}

fn posts(times: usize) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board
        .expect_add_comment()
        .times(times)
        .returning(|_, _, _| {
            Ok(Comment {
                id: "5".into(),
                ..Comment::default()
            })
        });
    board
}

fn ready_story(conn: &mut Db) -> Value {
    pull(conn, 7, "ABC-12", false);
    read(conn, &[lone("ABC-12", true, "indeterminate", "t1")])
}

#[test]
fn a_ready_pull_with_no_comment_is_posted_once() {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    assert_eq!(
        follow(&state_dir, &conn, &posts(1), &data),
        ["ABC-12: its status comment was posted"]
    );
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_failed_post_is_one_error_then_one_post_and_recovers() {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    let mut down = MockTicketBoard::new();
    down.expect_comments().returning(|_| Ok(Vec::new()));
    down.expect_add_comment().times(1).returning(|_, _, _| {
        Err(Fail::Failed {
            status: Some(500),
            line: "down".into(),
        })
    });
    follow(&state_dir, &conn, &down, &data);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    follow(&state_dir, &conn, &posts(1), &data);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn a_post_whose_note_was_lost_is_found_and_not_posted_again() {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    let posted = std::sync::Arc::new(std::sync::Mutex::new(Value::Null));
    let seen = std::sync::Arc::clone(&posted);
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board
        .expect_add_comment()
        .times(1)
        .returning(move |_, body, _| {
            *seen.lock().unwrap() = body["content"].clone();
            Ok(Comment::default())
        });
    follow(&state_dir, &conn, &board, &data);
    for kind in ["jira-own", "story-lines"] {
        for (key, _) in keep::Keep::on(&conn).notes(kind).unwrap() {
            keep::Keep::on(&conn).note_del(kind, &key).unwrap();
        }
    }
    let there = Comment::from_rest(&json!({"id": "5", "author": {"accountId": "me-id"},
        "body": {"type": "doc", "version": 1, "content": posted.lock().unwrap().clone()}}));
    assert_eq!(
        follow(&state_dir, &conn, &board_with(there, 0), &data),
        Vec::<String>::new()
    );
}

#[test]
fn draft_only_switch_off_teammates_story_and_done_ticket_post_nothing() {
    let draft = |conn: &Db| {
        let picture = Picture {
            key: "shop#7".into(),
            mine: true,
            ticket: "ABC-12".parse().ok(),
            flags: prw_pr::picture::PrFlags {
                draft: true,
                ..prw_pr::picture::PrFlags::default()
            },
            ..Picture::default()
        };
        let text = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(conn)
            .put_picture(PR, "shop#7", 1_000_000, &text)
            .unwrap();
    };
    let (state_dir, mut conn) = world(true);
    draft(&conn);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new()
    );

    let (state_dir, mut conn) = world(false);
    let data = ready_story(&mut conn);
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new()
    );

    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-31", false);
    let data = read(&mut conn, &[subtask("ABC-31", true, "indeterminate", "t1")]);
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new()
    );

    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-12", true);
    let data = read(&mut conn, &[lone("ABC-12", true, "done", "t1")]);
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new()
    );
}

#[test]
fn two_repos_ready_in_one_check_are_one_comment_with_two_rows() {
    let (state_dir, mut conn) = world(true);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}, {"repo": "acme/till", "name": "till"}]})
            .to_string(),
    )
    .unwrap();
    for (key, ticket) in [("shop#7", "ABC-31"), ("till#9", "ABC-33")] {
        let picture = Picture {
            key: key.into(),
            mine: true,
            ticket: ticket.parse().ok(),
            ..Picture::default()
        };
        let text = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(&conn)
            .put_picture(PR, key, 1_000_000, &text)
            .unwrap();
    }
    let data = read(
        &mut conn,
        &[
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, "indeterminate", "t1"),
            subtask("ABC-33", true, "indeterminate", "t1"),
        ],
    );
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board
        .expect_add_comment()
        .times(1)
        .withf(|key, body, _| {
            let rows = body["content"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|node| node["type"] == "table")
                .and_then(|table| table["content"].as_array())
                .map_or(0, Vec::len);
            key.as_str() == "ABC-30" && rows == 3
        })
        .returning(|_, _, _| Ok(Comment::default()));
    let both = HashMap::from([
        ("shop".to_string(), Vec::new()),
        ("till".to_string(), Vec::new()),
    ]);
    let said = StoryFollow {
        state_dir: &state_dir,
    }
    .follow(&conn, &board, &data, Some(&both));
    assert_eq!(said, ["ABC-30: its status comment was posted"]);
}

#[test]
fn an_own_subtask_over_with_no_code_posts_on_the_story() {
    let (state_dir, mut conn) = world(true);
    let rows = |category: &str| {
        [
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, category, "t1"),
            subtask("ABC-32", false, "indeterminate", "t1"),
        ]
    };
    let data = read(&mut conn, &rows("indeterminate"));
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new()
    );
    let data = read(&mut conn, &rows("done"));
    assert_eq!(
        follow(&state_dir, &conn, &posts(1), &data),
        ["ABC-30: its status comment was posted"]
    );
}

#[test]
fn old_stories_whose_subtasks_ended_before_the_first_look_get_no_comment() {
    let (state_dir, mut conn) = world(true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, "done", "t1"),
        ],
    );
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new()
    );
}

fn waiting_words(conn: &Db) {
    let nodes = adf::to_adf("Yes: open the cart.")["content"].clone();
    keep::Keep::on(conn)
        .note_put(
            super::KIND,
            "ABC-12 words",
            &json!([{"heading": "For QA", "nodes": nodes}]).to_string(),
        )
        .unwrap();
}

fn words_wait(conn: &Db) -> bool {
    !prw_jira::Words::kept(conn, &"ABC-12".parse().unwrap()).is_empty()
}

#[test]
fn waiting_words_go_up_at_the_next_check_and_a_failure_stays_one_error() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    waiting_words(&conn);
    let right = status_with("ABC-12", 7, "Merged (`6cb88fb`)", "me-id", "Nothing.");
    let board = |fails: bool| {
        let mut board = MockTicketBoard::new();
        let comment = right.clone();
        board
            .expect_comments()
            .returning(move |_| Ok(vec![comment.clone()]));
        board.expect_site().return_const("https://j.test");
        board
            .expect_edit_comment()
            .times(1)
            .returning(move |_, _, _| {
                if fails {
                    Err(Fail::Failed {
                        status: Some(500),
                        line: "Jira is down".into(),
                    })
                } else {
                    Ok(Comment::default())
                }
            });
        board
    };
    follow(&state_dir, &conn, &board(true), &data);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    assert!(words_wait(&conn));
    assert_eq!(
        follow(&state_dir, &conn, &board(false), &data),
        ["ABC-12: its words went into the status comment"]
    );
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert!(!words_wait(&conn));
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn words_with_no_comment_to_go_into_cost_no_call_until_the_story_changes() {
    let (state_dir, mut conn) = world(true);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    waiting_words(&conn);
    let none = |reads: usize| {
        let mut board = MockTicketBoard::new();
        board
            .expect_comments()
            .times(reads)
            .returning(|_| Ok(Vec::new()));
        board
    };
    follow(&state_dir, &conn, &none(2), &data);
    follow(&state_dir, &conn, &none(0), &data);
    assert!(words_wait(&conn));
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    follow(&state_dir, &conn, &none(2), &data);
    assert!(words_wait(&conn));
}
