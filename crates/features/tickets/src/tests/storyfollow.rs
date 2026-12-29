use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use prw_core::jira::adf;
use prw_core::jira::ticket::Comment;
use prw_core::jira::Fail;
use prw_core::session::StartError;
use prw_core::table::Who;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::MockTicketBoard;
use prw_errors::Record;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_store::testhelp::TestDb;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::StoryFollow;
use crate::event::StepEvent;
use crate::followed::Followed;
use crate::keptlines::KeptLines;
use crate::read::Read;
use crate::runparts::{sessions_starting, RunParts};
use crate::ticket::Ticket;
use crate::wordswait::WordsWait;
use prw_types::fresh_dir;

const T0: i64 = 1_000_000;
const LIMIT: i64 = 7200;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(finish: bool) -> (StateDir, Db) {
    let dir = fresh_dir(&format!(
        "prw-storyfollow-{}",
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let state_dir = StateDir::new(dir);
    let skill = state_dir.session_skills().join("skills/prw-pr-implement");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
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
    Read::keep(conn, Arc::new(data.clone()));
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
    followed(state_dir, conn, board, data, T0).lines
}

fn followed(
    state_dir: &StateDir,
    conn: &Db,
    board: &MockTicketBoard,
    data: &Value,
    now: i64,
) -> Followed {
    story_follow(state_dir, now).follow(conn, board, data, Some(&repos()))
}

fn story_follow(state_dir: &StateDir, now: i64) -> StoryFollow<'_> {
    StoryFollow {
        state_dir,
        now,
        limit: LIMIT,
    }
}

fn quiet() -> MockTicketBoard {
    MockTicketBoard::new()
}

fn board_with(comment: Comment, writes: usize) -> MockTicketBoard {
    board_checking(comment, writes, |_| {})
}

fn board_checking(
    comment: Comment,
    writes: usize,
    check: impl Fn(&Value) + Send + 'static,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .times(1)
        .returning(move |_| Ok(vec![comment.clone()]));
    board
        .expect_edit_comment_quietly()
        .times(writes)
        .returning(move |_, _, body| {
            check(body);
            Ok(Comment::default())
        });
    board
}

#[test]
fn a_story_is_edited_quietly_once_and_then_costs_no_call_until_it_changes() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let board = board_with(status_of("ABC-12", 7, "Open", "me-id"), 1);
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(said, ["ABC-12: its status comment was brought up to date"]);
    let kept = KeptLines::read(&conn, "ABC-12").unwrap().unwrap();
    assert_eq!(kept.updated, "t1");
    assert_eq!(kept.facts.pulls.len(), 1);
    assert_eq!(
        follow(&state_dir, &conn, &quiet(), &data),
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
    assert_eq!(
        KeptLines::read(&conn, "ABC-12").unwrap().unwrap().updated,
        "t2"
    );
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
    assert!(KeptLines::read(&conn, "ABC-12").unwrap().is_none());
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
    assert!(KeptLines::read(&conn, "ABC-12").unwrap().is_some());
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
    assert!(KeptLines::read(&conn, "ABC-12").unwrap().is_some());
    assert_eq!(
        follow(&state_dir, &conn, &quiet(), &data),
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
        let said = story_follow(&state_dir, T0)
            .follow(&conn, &board, &data, read_repos.as_ref())
            .lines;
        assert_eq!(said, Vec::<String>::new());
    }
    assert!(KeptLines::read(&conn, "ABC-12").unwrap().is_none());
}

#[test]
fn with_finish_in_jira_off_nothing_is_drawn() {
    let (state_dir, mut conn) = world(false);
    let data = merged_story(&mut conn, "ABC-12", 7);
    assert_eq!(
        follow(&state_dir, &conn, &quiet(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_busy_comment_lock_means_no_call_and_no_note() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let held = prw_core::filelock::FileLock::wait(&state_dir.comment_lock()).unwrap();
    assert_eq!(
        follow(&state_dir, &conn, &quiet(), &data),
        Vec::<String>::new()
    );
    assert!(KeptLines::read(&conn, "ABC-12").unwrap().is_none());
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

fn login_refused() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .times(1)
        .returning(|_| Err(Fail::Refused("401".into())));
    board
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
    let said = follow(&state_dir, &conn, &login_refused(), &data);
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
        follow(&state_dir, &conn, &quiet(), &data),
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

fn holds_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(all) => all.iter().any(holds_null),
        Value::Object(map) => map.values().any(holds_null),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

#[test]
fn a_teammates_new_status_is_sent_to_jira_with_no_empty_field() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-31", true);
    let rows = |status: &str, updated: &str| {
        let mut other = subtask("ABC-32", false, "indeterminate", updated);
        other["status"] = json!(status);
        [
            lone("ABC-30", true, "indeterminate", updated),
            subtask("ABC-31", true, "indeterminate", updated),
            other,
        ]
    };
    let waiting = "- [ABC-32](https://j.test/browse/ABC-32), Ana: Reopened.";
    let said = status_with("ABC-31", 7, "Merged (`6cb88fb`)", "me-id", waiting);
    let data = read(&mut conn, &rows("Reopened", "t1"));
    let board = board_with(said.clone(), 0);
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        Vec::<String>::new()
    );

    let data = read(&mut conn, &rows("Pending", "t2"));
    let board = board_checking(said, 1, |body| {
        let text = adf::plain(body);
        assert!(text.contains("ABC-32, Ana: Pending."), "{text}");
        assert!(!holds_null(body), "{body}");
    });
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        ["ABC-30: its status comment was brought up to date"]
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
        follow(&state_dir, &conn, &quiet(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_failed_post_is_one_error_then_one_post_and_recovers() {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    let (down, writes) = failing(Vec::new(), answers(500));
    follow(&state_dir, &conn, &down, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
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
    let said = story_follow(&state_dir, T0)
        .follow(&conn, &board, &data, Some(&both))
        .lines;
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

fn no_code_at_local(state_dir: &StateDir, conn: &mut Db) -> prw_store::registry::Registry {
    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);
    for event in [StepEvent::Plan, StepEvent::ByHand] {
        Ticket::of(conn, "ABC-12")
            .advance(conn, &reg, event, "test", Who::Session("p"), T0)
            .unwrap();
    }
    let work = state_dir.ticket_work(&"ABC-12".parse().unwrap());
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
    reg
}

fn worked(state_dir: &StateDir, conn: &mut Db, reg: &prw_store::registry::Registry) {
    let work = state_dir.ticket_work(&"ABC-12".parse().unwrap());
    fs::write(
        work.join("local.json"),
        json!({"parts": [{"part": "Sign the form", "result": "pass", "why": "seen"}]}).to_string(),
    )
    .unwrap();
    Ticket::of(conn, "ABC-12")
        .advance(conn, reg, StepEvent::Worked, "test", Who::Session("l"), T0)
        .unwrap();
}

#[test]
fn a_lone_no_code_ticket_gets_its_comment_at_its_end() {
    let (state_dir, mut conn) = world(true);
    let reg = no_code_at_local(&state_dir, &mut conn);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    assert_eq!(
        follow(&state_dir, &conn, &posts(0), &data),
        Vec::<String>::new(),
        "its local work goes on"
    );
    worked(&state_dir, &mut conn, &reg);
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board.expect_add_comment().times(1).returning(|_, body, _| {
        let text = adf::plain(body);
        assert!(text.contains("Waiting on\nNothing."), "{text}");
        assert!(text.contains("For QA\nNo: not yet"), "{text}");
        Ok(Comment::default())
    });
    let said = followed(&state_dir, &conn, &board, &data, T0 + 60);
    assert_eq!(said.lines, ["ABC-12: its status comment was posted"]);
    assert_eq!(
        said.resume,
        Vec::<String>::new(),
        "no PR was built, so no build session is resumed"
    );
    let (say, yours) = WordsWait::on_card(&conn, "ABC-12").unwrap();
    assert!(say.contains("ticket's chat") && yours, "{say}");
}

#[test]
fn a_status_comment_of_a_no_code_ticket_names_the_part_by_hand_then_nothing() {
    let (state_dir, mut conn) = world(true);
    let reg = no_code_at_local(&state_dir, &mut conn);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    let waits = |waiting: &str| {
        let markdown =
            format!("#### Status\n\n#### Waiting on\n{waiting}\n\n#### For QA\nNo: not yet");
        Comment::from_rest(
            &json!({"id": "5", "created": "2026-11-16T09:00:00.000+0000",
            "author": {"accountId": "me-id", "displayName": "Me"}, "body": adf::to_adf(&markdown)}),
        )
    };
    let by_hand = "A part by hand of [ABC-12](https://j.test/browse/ABC-12).";
    for (now, from, to) in [
        ("local", "Nothing.", "A part by hand of ABC-12."),
        ("moving_jira", by_hand, "Nothing."),
    ] {
        if now == "moving_jira" {
            worked(&state_dir, &mut conn, &reg);
        }
        assert_eq!(Ticket::of(&conn, "ABC-12").kept_state(), Some(now));
        let shown = waits(from);
        let mut board = MockTicketBoard::new();
        board
            .expect_comments()
            .returning(move |_| Ok(vec![shown.clone()]));
        board
            .expect_edit_comment_quietly()
            .times(1)
            .returning(move |_, _, body| {
                let text = adf::plain(body);
                assert!(text.contains(&format!("Waiting on\n{to}")), "{text}");
                Ok(Comment::default())
            });
        assert_eq!(
            follow(&state_dir, &conn, &board, &data),
            ["ABC-12: its status comment was brought up to date"],
            "{now}"
        );
    }
}

#[test]
fn a_no_code_ticket_with_a_yours_part_at_moving_jira_posts_nothing_and_starts_no_wait() {
    let (state_dir, mut conn) = world(true);
    let reg = no_code_at_local(&state_dir, &mut conn);
    let work = state_dir.ticket_work(&"ABC-12".parse().unwrap());
    fs::write(
        work.join("local.json"),
        json!({"parts": [{"part": "Sign the form", "result": "yours", "why": "seen"}]}).to_string(),
    )
    .unwrap();
    Ticket::of(&conn, "ABC-12")
        .advance(
            &mut conn,
            &reg,
            StepEvent::Worked,
            "test",
            Who::Session("l"),
            T0,
        )
        .unwrap();
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    let said = followed(&state_dir, &conn, &posts(0), &data, T0 + 60);
    assert_eq!(said.lines, Vec::<String>::new());
    assert_eq!(said.resume, Vec::<String>::new());
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);

    let markdown = "#### Status\n\n#### Waiting on\nNothing.\n\n#### For QA\nNo: not yet";
    let existing = Comment::from_rest(&json!({
        "id": "5",
        "created": "2026-11-16T09:00:00.000+0000",
        "author": {"accountId": "me-id", "displayName": "Me"},
        "body": adf::to_adf(markdown)
    }));
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .returning(move |_| Ok(vec![existing.clone()]));
    board
        .expect_edit_comment_quietly()
        .times(1)
        .returning(|_, _, body| {
            let text = adf::plain(body);
            assert!(text.contains("A part by hand of ABC-12."), "{text}");
            Ok(Comment::default())
        });
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    assert_eq!(
        follow(&state_dir, &conn, &board, &data),
        ["ABC-12: its status comment was brought up to date"]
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
    !prw_jira::Words::read(conn, &"ABC-12".parse().unwrap())
        .unwrap()
        .is_empty()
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
        follow(&state_dir, &conn, &quiet(), &data),
        Vec::<String>::new()
    );
}

fn with_qa(note: &str) -> Comment {
    let markdown = format!("#### Status\n\n#### Waiting on\nNothing.\n\n#### For QA\n{note}");
    Comment::from_rest(
        &json!({"id": "5", "created": "2026-11-16T09:00:00.000+0000",
        "author": {"accountId": "me-id", "displayName": "Me"}, "body": adf::to_adf(&markdown)}),
    )
}

fn board_of(comment: Comment) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .returning(move |_| Ok(vec![comment.clone()]));
    board
        .expect_edit_comment_quietly()
        .returning(|_, _, _| Ok(Comment::default()));
    board
}

fn just_ended() -> (StateDir, Db, Value) {
    let (state_dir, mut conn) = world(true);
    let open = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    let board = board_of(with_qa("No: not yet"));
    let first = followed(&state_dir, &conn, &board, &open, T0);
    assert_eq!(first.resume, Vec::<String>::new(), "its work goes on");
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
    let data = merged_story(&mut conn, "ABC-12", 7);
    (state_dir, conn, data)
}

fn resumed(state_dir: &StateDir, conn: &mut Db, now: i64) {
    let parts = RunParts::new();
    let run = parts.run(state_dir, None);
    WordsWait::resume(&run, conn, "ABC-12", now);
}

#[test]
fn words_owed_with_no_session_resume_once_then_name_you() {
    let (state_dir, mut conn, data) = just_ended();
    let board = board_of(with_qa("No: not yet"));
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 60).resume,
        ["ABC-12"]
    );
    let (say, yours) = WordsWait::on_card(&conn, "ABC-12").unwrap();
    assert!(say.starts_with("For QA is not written") && !yours, "{say}");
    resumed(&state_dir, &mut conn, T0 + 60);
    let next = followed(&state_dir, &conn, &board, &data, T0 + 120);
    assert_eq!(next.resume, Vec::<String>::new(), "once");
    let (say, yours) = WordsWait::on_card(&conn, "ABC-12").unwrap();
    assert!(say.contains("ticket's chat") && yours, "{say}");
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn a_story_that_ends_while_its_lines_cannot_be_read_owes_its_words_at_the_next_check() {
    let (state_dir, conn, data) = just_ended();
    TestDb::hide_note(&conn, "story-lines", "ABC-12").unwrap();
    let unread = followed(&state_dir, &conn, &quiet(), &data, T0 + 60);
    assert_eq!(unread.resume, Vec::<String>::new());
    TestDb::show_note(&conn, "story-lines", "ABC-12").unwrap();

    let board = board_of(with_qa("No: not yet"));
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 120).resume,
        ["ABC-12"]
    );
}

fn session_state(conn: &Db, state: &str) {
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = ?1",
            prw_store::store::params![state],
        )
    })
    .unwrap();
}

fn owing_with_an_ended_session() -> (StateDir, Db, Value) {
    let (state_dir, mut conn, data) = just_ended();
    let id: prw_types::SessionId = "ABC-12-shop-build".parse().unwrap();
    let record = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Build,
        key: prw_sessions::SessionKey::parse("ABC-12"),
        host: Some(id.clone()),
        ..prw_sessions::record::Record::new(id)
    };
    prw_sessions::record::Record::claim(&mut conn, &record, false).unwrap();
    session_state(&conn, "ended");
    (state_dir, conn, data)
}

fn a_try(
    state_dir: &StateDir,
    conn: &mut Db,
    now: i64,
    starts: fn() -> Result<(), StartError>,
) -> Option<String> {
    let parts = RunParts {
        sessions: sessions_starting(1, starts),
        ..RunParts::new()
    };
    WordsWait::resume(&parts.run(state_dir, None), conn, "ABC-12", now)
}

fn failed_try(state_dir: &StateDir, conn: &mut Db, now: i64) {
    let said = a_try(state_dir, conn, now, || {
        Err(StartError::EndedAtOnce("tmux".into()))
    });
    let line = said.expect("a line says why the session was not told");
    assert!(line.contains("was not told"), "{line}");
}

#[test]
fn a_failed_resume_is_tried_again_and_the_third_in_a_row_names_you() {
    let (state_dir, mut conn, data) = owing_with_an_ended_session();
    let board = board_of(with_qa("No: not yet"));
    for check in 1..=3 {
        let now = T0 + 60 * check;
        assert_eq!(
            followed(&state_dir, &conn, &board, &data, now).resume,
            ["ABC-12"],
            "check {check}"
        );
        failed_try(&state_dir, &mut conn, now);
        let (say, yours) = WordsWait::on_card(&conn, "ABC-12").unwrap();
        assert_eq!(yours, check == 3, "check {check}: {say}");
    }
    let next = followed(&state_dir, &conn, &board, &data, T0 + 240);
    assert_eq!(next.resume, Vec::<String>::new(), "no fourth try");
}

#[test]
fn a_try_that_works_after_a_failed_one_is_the_one_resume() {
    let (state_dir, mut conn, data) = owing_with_an_ended_session();
    let board = board_of(with_qa("No: not yet"));
    followed(&state_dir, &conn, &board, &data, T0 + 60);
    failed_try(&state_dir, &mut conn, T0 + 60);
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 120).resume,
        ["ABC-12"]
    );
    let line = a_try(&state_dir, &mut conn, T0 + 120, || Ok(())).unwrap();
    assert!(line.contains("session ABC-12-shop-build told"), "{line}");
    session_state(&conn, "ended");
    let next = followed(&state_dir, &conn, &board, &data, T0 + 180);
    assert_eq!(next.resume, Vec::<String>::new(), "told once");
    let (say, yours) = WordsWait::on_card(&conn, "ABC-12").unwrap();
    assert!(yours, "{say}");
}

#[test]
fn past_the_limit_is_one_errors_record_not_two() {
    let (state_dir, mut conn, data) = just_ended();
    let board = board_of(with_qa("No: not yet"));
    followed(&state_dir, &conn, &board, &data, T0 + 60);
    resumed(&state_dir, &mut conn, T0 + 60);
    let at = |now| followed(&state_dir, &conn, &board, &data, now).lines;
    assert_eq!(at(T0 + 59 + LIMIT), Vec::<String>::new());
    assert_eq!(
        at(T0 + 60 + LIMIT),
        ["ABC-12: For QA is not written, and no session is left to write it"]
    );
    assert_eq!(at(T0 + 120 + LIMIT), Vec::<String>::new());
    assert_eq!(open_errors(&conn), ["story-words:ABC-12"]);
    let count = Record::list(&conn, false).unwrap()[0].count;
    assert_eq!(count, 1);
}

#[test]
fn written_words_clear_the_wait_and_the_record() {
    let (state_dir, mut conn, data) = just_ended();
    let board = board_of(with_qa("No: not yet"));
    followed(&state_dir, &conn, &board, &data, T0 + 60);
    resumed(&state_dir, &mut conn, T0 + 60);
    followed(&state_dir, &conn, &board, &data, T0 + 60 + LIMIT);
    assert_eq!(open_errors(&conn), ["story-words:ABC-12"]);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    let written = board_of(with_qa("Yes: open the cart."));
    followed(&state_dir, &conn, &written, &data, T0 + 120 + LIMIT);
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn the_wait_goes_when_the_switch_is_off_or_the_story_is_done() {
    for (finish, category) in [(false, "indeterminate"), (true, "done")] {
        let (state_dir, mut conn, data) = just_ended();
        let board = board_of(with_qa("No: not yet"));
        followed(&state_dir, &conn, &board, &data, T0 + 60);
        resumed(&state_dir, &mut conn, T0 + 60);
        followed(&state_dir, &conn, &board, &data, T0 + 60 + LIMIT);
        assert_eq!(open_errors(&conn), ["story-words:ABC-12"]);
        let data = read(&mut conn, &[lone("ABC-12", true, category, "t2")]);
        fs::write(
            state_dir.config(),
            json!({"repos": [{"repo": "acme/shop", "name": "shop"}],
                "tickets": {"finish_in_jira": finish}})
            .to_string(),
        )
        .unwrap();
        followed(&state_dir, &conn, &board, &data, T0 + 120 + LIMIT);
        assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
        assert_eq!(open_errors(&conn), Vec::<String>::new());
    }
}

#[test]
fn a_story_that_ended_before_the_first_look_resumes_nobody() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let board = board_of(with_qa("No: not yet"));
    for now in [T0, T0 + 60, T0 + LIMIT] {
        let said = followed(&state_dir, &conn, &board, &data, now);
        assert_eq!(said.resume, Vec::<String>::new());
    }
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
}

#[test]
fn words_that_wait_to_go_up_are_not_owed_again() {
    let (state_dir, conn, data) = just_ended();
    waiting_words(&conn);
    let mut board = board_of(with_qa("No: not yet"));
    board.expect_edit_comment().returning(|_, _, _| {
        Err(Fail::Failed {
            status: Some(500),
            line: "Jira is down".into(),
        })
    });
    let said = followed(&state_dir, &conn, &board, &data, T0 + 60);
    assert_eq!(said.resume, Vec::<String>::new());
    assert!(words_wait(&conn));
}

#[test]
fn uploading_waiting_for_qa_words_clears_qa_empty_and_the_wait_in_the_same_check() {
    let upload_board = || {
        let mut board = MockTicketBoard::new();
        let comment = with_qa("No: not yet");
        board
            .expect_comments()
            .returning(move |_| Ok(vec![comment.clone()]));
        board.expect_site().return_const("https://j.test");
        board
            .expect_edit_comment()
            .times(1)
            .returning(|_, _, _| Ok(Comment::default()));
        board
    };

    let (state_dir, conn, data) = just_ended();
    followed(
        &state_dir,
        &conn,
        &board_of(with_qa("No: not yet")),
        &data,
        T0 + 60,
    );
    waiting_words(&conn);
    let said = followed(&state_dir, &conn, &upload_board(), &data, T0 + 120);
    assert_eq!(
        said.lines,
        ["ABC-12: its words went into the status comment"]
    );
    assert_eq!(said.resume, Vec::<String>::new());
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
    assert!(!KeptLines::read(&conn, "ABC-12").unwrap().unwrap().qa_empty);

    let (state_dir, mut conn, data) = just_ended();
    followed(
        &state_dir,
        &conn,
        &board_of(with_qa("No: not yet")),
        &data,
        T0 + 60,
    );
    resumed(&state_dir, &mut conn, T0 + 60);
    waiting_words(&conn);
    let said = followed(&state_dir, &conn, &upload_board(), &data, T0 + 60 + LIMIT);
    assert_eq!(
        said.lines,
        ["ABC-12: its words went into the status comment"]
    );
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
}

fn move_to_finishing(conn: &mut Db, key: &str) -> prw_store::registry::Registry {
    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);
    for (event, by) in [
        ("plan", "session:p"),
        ("written", "session:p"),
        ("build_it", "you"),
        ("test", "session:b"),
        ("pr_opened", "session:b"),
        ("merged", "check"),
    ] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, &reg, T0)
        .unwrap();
    }
    reg
}

fn live_build_session(conn: &mut Db, key: &str) {
    let id: prw_types::SessionId = format!("{key}-shop-build").parse().unwrap();
    let record = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Build,
        key: prw_sessions::SessionKey::parse(key),
        host: Some(id.clone()),
        ..prw_sessions::record::Record::new(id)
    };
    prw_sessions::record::Record::claim(conn, &record, false).unwrap();
}

#[test]
fn a_dead_session_in_finishing_is_resumed_not_treated_as_live() {
    let (state_dir, mut conn) = world(true);
    let open = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    followed(
        &state_dir,
        &conn,
        &board_of(with_qa("No: not yet")),
        &open,
        T0,
    );
    move_to_finishing(&mut conn, "ABC-12");
    let data = merged_story(&mut conn, "ABC-12", 7);

    let board = board_of(with_qa("No: not yet"));
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 60).resume,
        ["ABC-12"]
    );
    resumed(&state_dir, &mut conn, T0 + 60);
    assert_eq!(
        WordsWait::on_card(&conn, "ABC-12").map(|(_, yours)| yours),
        Some(true)
    );

    live_build_session(&mut conn, "ABC-12");
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 120).resume,
        Vec::<String>::new()
    );
    assert_eq!(
        WordsWait::on_card(&conn, "ABC-12").map(|(_, yours)| yours),
        Some(false)
    );
}

#[test]
fn step_done_with_none_suppresses_words_wait_and_resumes_nothing() {
    let (state_dir, mut conn, data) = just_ended();
    let reg = move_to_finishing(&mut conn, "ABC-12");
    let parts = RunParts::new();
    let run = parts.run(&state_dir, None);
    crate::words::Words {
        session: "",
        key: "ABC-12",
    }
    .step(
        &reg,
        &mut conn,
        &run,
        crate::StepSaid {
            word: "done",
            words: Some("none"),
        },
        Err(SignedOut::NothingSaved),
        T0 + 30,
    )
    .unwrap();
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
    let board = board_of(with_qa("No: not yet"));
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 60).resume,
        Vec::<String>::new()
    );
    assert_eq!(
        followed(&state_dir, &conn, &board, &data, T0 + 60 + LIMIT).resume,
        Vec::<String>::new()
    );
    assert_eq!(open_errors(&conn), Vec::<String>::new());

    let (state_dir, mut conn) = world(true);
    let reg = move_to_finishing(&mut conn, "ABC-12");
    let open = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    let board = board_of(with_qa("No: not yet"));
    followed(&state_dir, &conn, &board, &open, T0);
    let parts = RunParts::new();
    let run = parts.run(&state_dir, None);
    crate::words::Words {
        session: "",
        key: "ABC-12",
    }
    .step(
        &reg,
        &mut conn,
        &run,
        crate::StepSaid {
            word: "done",
            words: Some("none"),
        },
        Err(SignedOut::NothingSaved),
        T0 + 30,
    )
    .unwrap();
    let merged = merged_story(&mut conn, "ABC-12", 7);
    assert_eq!(
        followed(&state_dir, &conn, &board, &merged, T0 + 60).resume,
        Vec::<String>::new()
    );
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);

    let reopened = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t2"),
            json!({"key": "ABC-13", "title": "Sub", "url": "https://j.test/browse/ABC-13",
                "status": "In Progress", "category": "indeterminate", "subtask": true,
                "mine": true, "assignee": "Me", "updated": "t2",
                "parent": {"key": "ABC-12", "title": "Story"}}),
        ],
    );
    followed(&state_dir, &conn, &board, &reopened, T0 + 120);
    pull(&conn, 8, "ABC-13", true);
    let ended_again = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t3"),
            json!({"key": "ABC-13", "title": "Sub", "url": "https://j.test/browse/ABC-13",
                "status": "Closed", "category": "done", "subtask": true,
                "mine": true, "assignee": "Me", "updated": "t3",
                "parent": {"key": "ABC-12", "title": "Story"}}),
        ],
    );
    assert_eq!(
        followed(&state_dir, &conn, &board, &ended_again, T0 + 180).resume,
        ["ABC-12"]
    );
}

#[test]
fn direct_for_qa_upload_suppresses_words_wait_when_story_row_is_absent_or_unchanged() {
    let give_for_qa = |state_dir: &StateDir, conn: &Db, story: &str| {
        let file = state_dir.join("qa.md");
        fs::write(&file, "Yes: open the cart.").unwrap();
        let file_str = file.to_string_lossy().into_owned();
        let prw_jira::Given::Said(words) =
            prw_jira::Given::read(Some(&file_str), Some("For QA"), None).unwrap()
        else {
            panic!("expected words");
        };
        let mut board = quiet();
        board.expect_site().return_const("https://j.test");
        board.expect_me().returning(|| {
            Ok(prw_core::jira::ticket::Person {
                account_id: "me-id".parse().ok(),
                ..prw_core::jira::ticket::Person::default()
            })
        });
        let comment = with_qa("No: not yet");
        board
            .expect_comments()
            .returning(move |_| Ok(vec![comment.clone()]));
        board
            .expect_edit_comment()
            .times(1)
            .returning(|_, _, _| Ok(Comment::default()));
        let key: prw_types::TicketKey = story.parse().unwrap();
        prw_jira::WordsUp {
            board: &board,
            conn,
            state_dir,
        }
        .give(&key, &words)
        .unwrap();
    };

    let (state_dir, conn, data) = just_ended();
    followed(
        &state_dir,
        &conn,
        &board_of(with_qa("No: not yet")),
        &data,
        T0 + 60,
    );
    assert!(WordsWait::on_card(&conn, "ABC-12").is_some());
    give_for_qa(&state_dir, &conn, "ABC-12");
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
    let next = followed(&state_dir, &conn, &quiet(), &data, T0 + 120);
    assert_eq!(next.resume, Vec::<String>::new());
    let late = followed(&state_dir, &conn, &quiet(), &data, T0 + 60 + LIMIT);
    assert_eq!(late.lines, Vec::<String>::new());
    assert_eq!(open_errors(&conn), Vec::<String>::new());

    let (state_dir, mut conn) = world(true);
    let open = read(
        &mut conn,
        &[
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, "indeterminate", "t1"),
        ],
    );
    followed(
        &state_dir,
        &conn,
        &board_of(with_qa("No: not yet")),
        &open,
        T0,
    );
    pull(&conn, 7, "ABC-31", true);
    let ended = read(
        &mut conn,
        &[
            lone("ABC-30", true, "indeterminate", "t1"),
            subtask("ABC-31", true, "done", "t2"),
        ],
    );
    assert_eq!(
        followed(
            &state_dir,
            &conn,
            &board_of(with_qa("No: not yet")),
            &ended,
            T0 + 60
        )
        .resume,
        ["ABC-30"]
    );
    give_for_qa(&state_dir, &conn, "ABC-30");
    assert_eq!(WordsWait::on_card(&conn, "ABC-30"), None);
    let unchanged = followed(&state_dir, &conn, &quiet(), &ended, T0 + 120);
    assert_eq!(unchanged.resume, Vec::<String>::new());
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn follow_parses_each_pr_picture_once_per_round_regardless_of_story_count() {
    let prs = 8usize;
    for stories in [3usize, 6] {
        let (state_dir, mut conn) = world(true);
        let mut rows = Vec::new();
        for i in 1..=stories {
            let key = format!("ABC-{}", 10 + i);
            pull(&conn, i as u64, &key, true);
            rows.push(lone(&key, true, "indeterminate", "t1"));
        }
        for i in (stories + 1)..=prs {
            pull(&conn, i as u64, &format!("XYZ-{}", 100 + i), true);
        }
        let data = read(&mut conn, &rows);
        let mut board = quiet();
        board.expect_comments().returning(|key| {
            let num: u64 = key.as_str().rsplit('-').next().unwrap().parse().unwrap();
            Ok(vec![status_of(key.as_str(), num - 10, "Open", "me-id")])
        });
        board
            .expect_edit_comment_quietly()
            .returning(|_, _, _| Ok(Comment::default()));
        crate::prs::reset_picture_parses();
        let said = follow(&state_dir, &conn, &board, &data);
        assert_eq!(said.len(), stories);
        let passes = crate::prs::picture_parses().div_ceil(prs);
        assert_eq!(
            passes, 1,
            "expected 1 pass for {stories} stories and {prs} PRs, got {passes}"
        );
    }
}

#[test]
fn follow_builds_its_row_index_teammate_set_and_kept_notes_once_regardless_of_story_count() {
    for stories in [1usize, 3, 10] {
        let (state_dir, mut conn) = world(true);
        let mut rows = Vec::new();
        for i in 1..=stories {
            let key = format!("ABC-{}", 10 + i);
            pull(&conn, i as u64, &key, true);
            rows.push(lone(&key, true, "indeterminate", "t1"));
        }
        let data = read(&mut conn, &rows);
        let mut board = quiet();
        board.expect_comments().returning(|key| {
            let num: u64 = key.as_str().rsplit('-').next().unwrap().parse().unwrap();
            Ok(vec![status_of(key.as_str(), num - 10, "Open", "me-id")])
        });
        board
            .expect_edit_comment_quietly()
            .returning(|_, _, _| Ok(Comment::default()));
        crate::read::reset_row_scans();
        crate::points::reset_foreign_builds();
        crate::keptlines::reset_note_reads();
        let said = follow(&state_dir, &conn, &board, &data);
        assert_eq!(said.len(), stories);
        let counts = (
            crate::read::row_scans(),
            crate::points::foreign_builds(),
            crate::keptlines::note_reads(),
        );
        assert_eq!(
            counts,
            (1, 1, 1),
            "row scans, teammate sets, kept note reads for {stories} stories"
        );
    }
}

fn teammates_pull(conn: &Db, number: u64, ticket: &str) {
    let key = format!("shop#{number}");
    let picture = Picture {
        key: key.clone(),
        mine: false,
        ticket: ticket.parse().ok(),
        title: format!("{ticket} Adds the other half"),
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

fn status_naming(ticket: &str, rows: &[(u64, &str)]) -> Comment {
    let lines: Vec<String> = rows
        .iter()
        .map(|(number, state)| {
            format!("| {ticket} | Adds it | [shop#{number}](https://github.com/acme/shop/pull/{number}) | {state} |")
        })
        .collect();
    let markdown = format!(
        "## Status\n## Pull requests\n| Subtask | What | Pull request | State |\n|---|---|---|---|\n{}\n## Waiting on\nNothing.\n## Not changed\nNothing.",
        lines.join("\n")
    );
    Comment::from_rest(
        &json!({"id": "5", "created": "2026-11-16T09:00:00.000+0000",
        "author": {"accountId": "me-id", "displayName": "Me"}, "body": adf::to_adf(&markdown)}),
    )
}

struct Counted {
    reads: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    writes: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Counted {
    fn reads(&self) -> usize {
        self.reads.lock().unwrap().len()
    }

    fn writes(&self) -> usize {
        self.writes.lock().unwrap().len()
    }

    fn reads_of(&self, key: &str) -> usize {
        self.reads
            .lock()
            .unwrap()
            .iter()
            .filter(|one| *one == key)
            .count()
    }
}

fn counting(
    comments: impl Fn(&str) -> Vec<Comment> + Send + 'static,
) -> (MockTicketBoard, Counted) {
    let counted = Counted {
        reads: std::sync::Arc::default(),
        writes: std::sync::Arc::default(),
    };
    let (reads, writes, posts) = (
        std::sync::Arc::clone(&counted.reads),
        std::sync::Arc::clone(&counted.writes),
        std::sync::Arc::clone(&counted.writes),
    );
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(move |key| {
        reads.lock().unwrap().push(key.to_string());
        Ok(comments(key.as_str()))
    });
    board
        .expect_edit_comment_quietly()
        .returning(move |key, _, _| {
            writes.lock().unwrap().push(key.to_string());
            Ok(Comment::default())
        });
    board.expect_add_comment().returning(move |key, _, _| {
        posts.lock().unwrap().push(key.to_string());
        Ok(Comment {
            id: "6".into(),
            ..Comment::default()
        })
    });
    board.expect_site().return_const("https://j.test");
    (board, counted)
}

fn three_quiet_stories(conn: &mut Db) -> Value {
    pull(conn, 7, "ABC-12", true);
    pull(conn, 8, "ABC-13", true);
    teammates_pull(conn, 9, "ABC-13");
    read(
        conn,
        &[
            lone("ABC-12", true, "indeterminate", "t1"),
            lone("ABC-13", true, "indeterminate", "t1"),
            lone("ABC-14", true, "indeterminate", "t1"),
        ],
    )
}

fn quiet_comments(key: &str) -> Vec<Comment> {
    match key {
        "ABC-12" => vec![status_naming("ABC-12", &[(7, "Merged (`6cb88fb`)")])],
        "ABC-13" => vec![status_naming(
            "ABC-13",
            &[(8, "Merged (`6cb88fb`)"), (9, "Open")],
        )],
        _ => Vec::new(),
    }
}

#[test]
fn a_second_quiet_round_reads_no_story_comments() {
    let (state_dir, mut conn) = world(true);
    let data = three_quiet_stories(&mut conn);
    let (board, counted) = counting(quiet_comments);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 3);
    let first_writes = counted.writes();
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 3, "{:?}", counted.reads.lock().unwrap());
    assert_eq!(counted.writes(), first_writes);
}

#[test]
fn a_merged_pull_after_a_quiet_round_reads_and_writes_its_story_once() {
    let (state_dir, mut conn) = world(true);
    pull(&conn, 7, "ABC-12", false);
    pull(&conn, 8, "ABC-13", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-12", true, "indeterminate", "t1"),
            lone("ABC-13", true, "indeterminate", "t1"),
        ],
    );
    let (board, counted) = counting(|key| match key {
        "ABC-12" => vec![status_naming("ABC-12", &[(7, "Open")])],
        _ => vec![status_naming("ABC-13", &[(8, "Merged (`6cb88fb`)")])],
    });
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 2);
    let before = counted.writes();
    pull(&conn, 7, "ABC-12", true);
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(said, ["ABC-12: its status comment was brought up to date"]);
    assert_eq!(counted.reads_of("ABC-12"), 2);
    assert_eq!(counted.reads_of("ABC-13"), 1);
    assert_eq!(counted.writes(), before + 1);
}

#[test]
fn a_story_with_words_that_cannot_be_written_is_tried_once() {
    let (state_dir, mut conn) = world(true);
    let data = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t1")]);
    waiting_words(&conn);
    let (board, counted) = counting(|_| Vec::new());
    follow(&state_dir, &conn, &board, &data);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 1, "{:?}", counted.reads.lock().unwrap());
    assert!(words_wait(&conn));
    let moved = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    follow(&state_dir, &conn, &board, &moved);
    assert_eq!(counted.reads(), 2, "{:?}", counted.reads.lock().unwrap());
    assert!(words_wait(&conn));
}

#[test]
fn a_story_left_unread_by_a_busy_lock_is_read_at_the_next_check_because_nothing_was_seen() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let (board, counted) = counting(|key| vec![status_naming(key, &[(7, "Merged (`6cb88fb`)")])]);
    let held = prw_core::filelock::FileLock::wait(&state_dir.comment_lock()).unwrap();
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 0);
    drop(held);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 1);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads(), 1);
}

const REFUSED_NOTE: &str = "ABC-12 refused";
const NEW_WORDS_HINT: &str = "Jira refused these words. It is tried again when the ticket or its pull requests change, or PR Watch is updated.";
const NEXT_CHECK_HINT: &str = "It is tried again at the next check.";

fn answers(status: u16) -> Fail {
    Fail::Failed {
        status: Some(status),
        line: format!("HTTP {status}"),
    }
}

fn reading(comments: Result<Vec<Comment>, Fail>) -> (MockTicketBoard, Arc<AtomicU32>) {
    let reads = Arc::new(AtomicU32::new(0));
    let seen = Arc::clone(&reads);
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
        comments.clone()
    });
    (board, reads)
}

fn failing(comments: Vec<Comment>, fail: Fail) -> (MockTicketBoard, Arc<AtomicU32>) {
    let writes = Arc::new(AtomicU32::new(0));
    let (edits, posts) = (Arc::clone(&writes), Arc::clone(&writes));
    let refusal = fail.clone();
    let (mut board, _) = reading(Ok(comments));
    board
        .expect_edit_comment_quietly()
        .returning(move |_, _, _| {
            edits.fetch_add(1, Ordering::SeqCst);
            Err(fail.clone())
        });
    board.expect_add_comment().returning(move |_, _, _| {
        posts.fetch_add(1, Ordering::SeqCst);
        Err(refusal.clone())
    });
    (board, writes)
}

fn wrong_row() -> Vec<Comment> {
    vec![status_of("ABC-12", 7, "Draft", "me-id")]
}

fn refused_note(conn: &Db) -> Option<String> {
    keep::Keep::on(conn)
        .note_get(super::KIND, REFUSED_NOTE)
        .unwrap()
}

fn hint(conn: &Db) -> Option<String> {
    let mut open = Record::list(conn, false).unwrap();
    assert_eq!(open.len(), 1, "{open:?}");
    open.remove(0).fix_hint
}

fn refused_edit() -> (StateDir, Db, Value) {
    failed_edit(400)
}

fn failed_edit(status: u16) -> (StateDir, Db, Value) {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    let (board, writes) = failing(wrong_row(), answers(status));
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    (state_dir, conn, data)
}

fn finish_in_jira(state_dir: &StateDir, on: bool) {
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}],
            "tickets": {"finish_in_jira": on}})
        .to_string(),
    )
    .unwrap();
}

#[test]
fn words_jira_refuses_are_sent_once_and_their_error_stays_open() {
    for comments in [wrong_row(), Vec::new()] {
        let (state_dir, mut conn) = world(true);
        let data = ready_story(&mut conn);
        let (board, writes) = failing(comments, answers(400));
        for _ in 0..3 {
            follow(&state_dir, &conn, &board, &data);
            assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
        }
        assert_eq!(writes.load(Ordering::SeqCst), 1, "writes in three checks");
    }
}

#[test]
fn refused_words_are_sent_again_when_a_pull_request_of_the_story_merges() {
    let (state_dir, conn, data) = refused_edit();
    pull(&conn, 7, "ABC-12", true);
    let board = board_with(wrong_row().remove(0), 1);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert_eq!(refused_note(&conn), None);
}

#[test]
fn refused_words_are_sent_again_once_per_change_of_the_ticket() {
    let (state_dir, mut conn, _) = refused_edit();
    let moved = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    let (board, writes) = failing(wrong_row(), answers(400));
    follow(&state_dir, &conn, &board, &moved);
    follow(&state_dir, &conn, &board, &moved);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
}

#[test]
fn a_failure_that_is_not_about_the_words_is_tried_at_every_check() {
    let network = Fail::Network {
        reach: prw_core::reach::Reach::Lost,
        line: "no answer".into(),
    };
    for fail in [answers(500), answers(429), answers(403), network] {
        let (state_dir, mut conn) = world(true);
        let data = ready_story(&mut conn);
        let (board, writes) = failing(wrong_row(), fail.clone());
        for check in 1..=3 {
            follow(&state_dir, &conn, &board, &data);
            assert_eq!(writes.load(Ordering::SeqCst), check, "{fail:?}");
            assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
        }
        assert_eq!(refused_note(&conn), None);
    }
}

#[test]
fn another_failure_after_a_refusal_drops_the_refused_note() {
    let (state_dir, mut conn, _) = refused_edit();
    assert!(refused_note(&conn).is_some());
    let moved = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    let (board, _) = failing(wrong_row(), answers(500));
    follow(&state_dir, &conn, &board, &moved);
    assert_eq!(refused_note(&conn), None);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
}

#[test]
fn the_error_of_refused_words_stays_open_when_the_story_is_not_reached() {
    let (state_dir, mut conn, _) = refused_edit();
    let ours = lone("ABC-12", true, "indeterminate", "t2");
    let moved = read(&mut conn, std::slice::from_ref(&ours));
    story_follow(&state_dir, T0).follow(&conn, &quiet(), &moved, None);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);

    let held = prw_core::filelock::FileLock::wait(&state_dir.comment_lock()).unwrap();
    follow(&state_dir, &conn, &quiet(), &moved);
    drop(held);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);

    pull(&conn, 6, "ABC-11", true);
    let data = read(
        &mut conn,
        &[lone("ABC-11", true, "indeterminate", "t1"), ours],
    );
    follow(&state_dir, &conn, &login_refused(), &data);
    let mut open = open_errors(&conn);
    open.sort();
    assert_eq!(open, ["story-comment:ABC-11", "story-comment:ABC-12"]);
}

#[test]
fn a_story_closed_in_jira_drops_its_refused_note_and_its_error() {
    let (state_dir, mut conn, _) = refused_edit();
    assert!(refused_note(&conn).is_some());
    let closed = read(&mut conn, &[lone("ABC-12", true, "done", "t2")]);
    follow(&state_dir, &conn, &quiet(), &closed);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert_eq!(refused_note(&conn), None);
}

#[test]
fn finish_in_jira_off_drops_the_refusal_and_on_again_sends_once() {
    let (state_dir, conn, data) = refused_edit();
    assert!(refused_note(&conn).is_some());
    finish_in_jira(&state_dir, false);
    follow(&state_dir, &conn, &quiet(), &data);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert_eq!(refused_note(&conn), None);
    finish_in_jira(&state_dir, true);
    let (board, writes) = failing(wrong_row(), answers(400));
    follow(&state_dir, &conn, &board, &data);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
}

#[test]
fn words_refused_under_another_version_are_sent_once_more() {
    let (state_dir, conn, data) = refused_edit();
    let mut note: Value = serde_json::from_str(&refused_note(&conn).unwrap()).unwrap();
    note["version"] = json!("0.0.1");
    keep::Keep::on(&conn)
        .note_put(super::KIND, REFUSED_NOTE, &note.to_string())
        .unwrap();
    let (board, writes) = failing(wrong_row(), answers(400));
    follow(&state_dir, &conn, &board, &data);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
}

#[test]
fn the_hint_says_when_the_write_is_tried_again() {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    for (status, says) in [
        (500, NEXT_CHECK_HINT),
        (400, NEW_WORDS_HINT),
        (400, NEW_WORDS_HINT),
    ] {
        let (board, _) = failing(wrong_row(), answers(status));
        follow(&state_dir, &conn, &board, &data);
        assert_eq!(hint(&conn).as_deref(), Some(says), "{status}");
    }
}

fn every_draw_closes_its_error(state_dir: &StateDir, conn: &Db, data: &Value) {
    let (board, _) = counting(|key| vec![status_of(key, 7, "Draft", "me-id")]);
    follow(state_dir, conn, &board, data);
    assert_eq!(open_errors(conn), Vec::<String>::new());
}

#[test]
fn a_failed_write_stays_in_errors_while_its_repo_is_not_read() {
    let (state_dir, conn, data) = failed_edit(500);
    story_follow(&state_dir, T0).follow(&conn, &quiet(), &data, None);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    every_draw_closes_its_error(&state_dir, &conn, &data);
}

#[test]
fn a_failed_write_stays_in_errors_while_the_comment_lock_is_taken() {
    let (state_dir, conn, data) = failed_edit(500);
    let held = prw_core::filelock::FileLock::wait(&state_dir.comment_lock()).unwrap();
    follow(&state_dir, &conn, &quiet(), &data);
    drop(held);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    every_draw_closes_its_error(&state_dir, &conn, &data);
}

#[test]
fn a_failed_write_stays_in_errors_when_an_earlier_story_meets_a_refused_login() {
    let (state_dir, mut conn, _) = failed_edit(500);
    pull(&conn, 6, "ABC-11", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-11", true, "indeterminate", "t1"),
            lone("ABC-12", true, "indeterminate", "t1"),
        ],
    );
    follow(&state_dir, &conn, &login_refused(), &data);
    let mut open = open_errors(&conn);
    open.sort();
    assert_eq!(open, ["story-comment:ABC-11", "story-comment:ABC-12"]);
    every_draw_closes_its_error(&state_dir, &conn, &data);
}

#[test]
fn a_failed_write_stays_in_errors_while_ten_other_stories_come_first() {
    let (state_dir, mut conn, _) = failed_edit(500);
    let mut rows = Vec::new();
    for number in 20..30 {
        let key = format!("ABC-{number}");
        pull(&conn, number, &key, true);
        rows.push(lone(&key, true, "indeterminate", "t1"));
    }
    rows.push(lone("ABC-12", true, "indeterminate", "t1"));
    let data = read(&mut conn, &rows);
    let (board, counted) = counting(|key| vec![status_of(key, 7, "Draft", "me-id")]);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!((counted.reads(), counted.reads_of("ABC-12")), (10, 0));
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    every_draw_closes_its_error(&state_dir, &conn, &data);
}

const GIVEN_NOTE: &str = "ABC-12 words-refused";
const OTHER_WORDS_HINT: &str = "Jira refused these words. They are sent again when the ticket changes, when its session gives other words, or when PR Watch is updated.";

fn given_note(conn: &Db) -> Option<String> {
    keep::Keep::on(conn)
        .note_get(super::KIND, GIVEN_NOTE)
        .unwrap()
}

fn up_to_date() -> Vec<Comment> {
    vec![status_with(
        "ABC-12",
        7,
        "Merged (`6cb88fb`)",
        "me-id",
        "Nothing.",
    )]
}

fn answering_words(
    comments: Vec<Comment>,
    answer: Result<(), Fail>,
) -> (MockTicketBoard, Arc<AtomicU32>) {
    let writes = Arc::new(AtomicU32::new(0));
    let edits = Arc::clone(&writes);
    let (mut board, _) = reading(Ok(comments));
    board.expect_me().returning(|| {
        Ok(prw_core::jira::ticket::Person {
            account_id: "me-id".parse().ok(),
            ..Default::default()
        })
    });
    board.expect_site().return_const("https://j.test");
    board
        .expect_edit_comment_quietly()
        .returning(|_, _, _| Ok(Comment::default()));
    board.expect_edit_comment().returning(move |_, _, _| {
        edits.fetch_add(1, Ordering::SeqCst);
        answer.clone().map(|()| Comment::default())
    });
    (board, writes)
}

fn words_refused_once() -> (StateDir, Db, Value) {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    waiting_words(&conn);
    let (board, writes) = answering_words(up_to_date(), Err(answers(400)));
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    (state_dir, conn, data)
}

#[test]
fn a_sessions_words_jira_refuses_are_sent_once_and_their_error_stays_open() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    waiting_words(&conn);
    let (board, writes) = answering_words(up_to_date(), Err(answers(400)));
    for _ in 0..3 {
        follow(&state_dir, &conn, &board, &data);
        assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
        assert_eq!(hint(&conn).as_deref(), Some(OTHER_WORDS_HINT));
        assert!(words_wait(&conn));
    }
    assert_eq!(writes.load(Ordering::SeqCst), 1, "writes in three checks");
}

#[test]
fn a_sessions_refused_words_go_up_once_the_ticket_changed() {
    let (state_dir, mut conn, _) = words_refused_once();
    let moved = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
    let (board, writes) = answering_words(up_to_date(), Ok(()));
    follow(&state_dir, &conn, &board, &moved);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert!(!words_wait(&conn));
    assert_eq!(given_note(&conn), None);
}

#[test]
fn a_failure_that_does_not_refuse_a_sessions_words_is_tried_at_every_check() {
    let network = Fail::Network {
        reach: prw_core::reach::Reach::Lost,
        line: "no answer".into(),
    };
    for fail in [answers(500), answers(429), network] {
        let (state_dir, mut conn, _) = words_refused_once();
        let moved = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);
        let (board, writes) = answering_words(up_to_date(), Err(fail.clone()));
        for check in 1..=3 {
            follow(&state_dir, &conn, &board, &moved);
            assert_eq!(writes.load(Ordering::SeqCst), check, "{fail:?}");
            assert_eq!(hint(&conn).as_deref(), Some(NEXT_CHECK_HINT));
            assert_eq!(given_note(&conn), None);
        }
    }
}

#[test]
fn drawn_facts_leave_the_error_of_refused_words_open() {
    let (state_dir, mut conn) = world(true);
    let data = ready_story(&mut conn);
    waiting_words(&conn);
    let open = vec![status_of("ABC-12", 7, "Open", "me-id")];
    let (board, writes) = answering_words(open, Err(answers(400)));
    follow(&state_dir, &conn, &board, &data);
    pull(&conn, 7, "ABC-12", true);
    let said = follow(&state_dir, &conn, &board, &data);
    assert!(
        said.contains(&"ABC-12: its status comment was brought up to date".to_string()),
        "{said:?}"
    );
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    assert_eq!(hint(&conn).as_deref(), Some(OTHER_WORDS_HINT));
    let shown = Record::list(&conn, false).unwrap().remove(0);
    assert_eq!(shown.detail.as_deref(), Some("HTTP 400"));
    assert_eq!(writes.load(Ordering::SeqCst), 1);
}

#[test]
fn a_read_of_the_comments_jira_refuses_is_tried_at_every_check() {
    for words in [false, true] {
        let (state_dir, mut conn) = world(true);
        let data = merged_story(&mut conn, "ABC-12", 7);
        if words {
            let (board, _) = answering_words(up_to_date(), Ok(()));
            follow(&state_dir, &conn, &board, &data);
            waiting_words(&conn);
        }
        let (board, reads) = reading(Err(answers(400)));
        for check in 1..=3 {
            follow(&state_dir, &conn, &board, &data);
            assert_eq!(reads.load(Ordering::SeqCst), check, "words: {words}");
            assert_eq!(refused_note(&conn), None);
            assert_eq!(given_note(&conn), None);
            assert_eq!(hint(&conn).as_deref(), Some(NEXT_CHECK_HINT));
        }
    }
}

#[test]
fn a_sessions_words_refused_under_another_version_are_sent_once_more() {
    let (state_dir, conn, data) = words_refused_once();
    let mut note: Value = serde_json::from_str(&given_note(&conn).unwrap()).unwrap();
    note["version"] = json!("0.0.1");
    keep::Keep::on(&conn)
        .note_put(super::KIND, GIVEN_NOTE, &note.to_string())
        .unwrap();
    let (board, writes) = answering_words(up_to_date(), Err(answers(400)));
    follow(&state_dir, &conn, &board, &data);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
}

#[test]
fn finish_in_jira_off_drops_the_refusal_of_a_sessions_words_and_on_again_sends_once() {
    let (state_dir, conn, data) = words_refused_once();
    finish_in_jira(&state_dir, false);
    follow(&state_dir, &conn, &quiet(), &data);
    assert_eq!(given_note(&conn), None);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    assert!(words_wait(&conn));
    finish_in_jira(&state_dir, true);
    let (board, writes) = answering_words(up_to_date(), Err(answers(400)));
    follow(&state_dir, &conn, &board, &data);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(writes.load(Ordering::SeqCst), 1);
}

#[test]
fn words_refused_as_they_were_given_are_sent_once_more_and_open_an_error() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let story = "ABC-12".parse().unwrap();
    waiting_words(&conn);
    let words = prw_jira::Words::read(&conn, &story).unwrap();
    keep::Keep::on(&conn)
        .note_del(super::KIND, "ABC-12 words")
        .unwrap();
    let (board, writes) = answering_words(up_to_date(), Err(answers(400)));
    follow(&state_dir, &conn, &board, &data);
    prw_jira::WordsUp {
        board: &board,
        conn: &conn,
        state_dir: &state_dir,
    }
    .give(&story, &words)
    .unwrap();
    assert_eq!(open_errors(&conn), Vec::<String>::new());
    for _ in 0..2 {
        follow(&state_dir, &conn, &board, &data);
        assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
    }
    assert_eq!(writes.load(Ordering::SeqCst), 2, "the session's and one");
}

#[test]
fn an_acknowledged_error_of_refused_words_does_not_come_back_at_every_check() {
    let (state_dir, mut conn, data) = words_refused_once();
    Record::acknowledge(&mut conn, None, T0).unwrap();
    follow(&state_dir, &conn, &quiet(), &data);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn the_error_of_refused_words_stays_open_when_their_story_is_not_reached() {
    let (state_dir, mut conn, _) = words_refused_once();
    let ours = lone("ABC-12", true, "indeterminate", "t2");
    let mut rows: Vec<Value> = (20..30)
        .map(|number| {
            let key = format!("ABC-{number}");
            pull(&conn, number, &key, true);
            lone(&key, true, "indeterminate", "t1")
        })
        .collect();
    rows.push(ours);
    let data = read(&mut conn, &rows);
    let (board, counted) = counting(|key| vec![status_of(key, 7, "Draft", "me-id")]);
    follow(&state_dir, &conn, &board, &data);
    assert_eq!(counted.reads_of("ABC-12"), 0);
    assert_eq!(open_errors(&conn), ["story-comment:ABC-12"]);
}

#[test]
fn a_story_closed_in_jira_drops_the_refusal_of_its_sessions_words() {
    let (state_dir, mut conn, _) = words_refused_once();
    let closed = read(&mut conn, &[lone("ABC-12", true, "done", "t2")]);
    follow(&state_dir, &conn, &quiet(), &closed);
    assert_eq!(given_note(&conn), None);
    assert_eq!(open_errors(&conn), Vec::<String>::new());
}

#[test]
fn a_refusal_that_cannot_be_read_for_a_moment_is_kept_and_nothing_is_sent() {
    let (state_dir, conn, data) = words_refused_once();
    let before = given_note(&conn);
    TestDb::hide_note(&conn, super::KIND, GIVEN_NOTE).unwrap();
    let (board, writes) = answering_words(up_to_date(), Err(answers(400)));
    follow(&state_dir, &conn, &board, &data);
    TestDb::show_note(&conn, super::KIND, GIVEN_NOTE).unwrap();
    assert_eq!(given_note(&conn), before);
    assert_eq!(writes.load(Ordering::SeqCst), 0);
}

#[test]
fn a_storys_comment_stays_as_it_is_while_the_pull_requests_cannot_be_read() {
    let (state_dir, mut conn) = world(true);
    let data = merged_story(&mut conn, "ABC-12", 7);
    let board = board_with(status_of("ABC-12", 7, "Open", "me-id"), 1);
    follow(&state_dir, &conn, &board, &data);
    let kept = KeptLines::read(&conn, "ABC-12").unwrap();
    let changed = read(&mut conn, &[lone("ABC-12", true, "indeterminate", "t2")]);

    TestDb::rename_table(&state_dir.db(), "pictures", "pictures_gone").unwrap();
    let (lines, logged) = prw_core::log::captured(|| follow(&state_dir, &conn, &quiet(), &changed));

    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(KeptLines::read(&conn, "ABC-12").unwrap(), kept);
    assert_eq!(
        logged,
        ["bringing the stories' status comments up to date waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
    );
}
