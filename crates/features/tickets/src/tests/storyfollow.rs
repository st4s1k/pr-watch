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
use crate::storylines::StoryLines;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(chosen: &[&str], finish: bool) -> (StateDir, Db) {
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
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}], "jira_draw": chosen,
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
fn a_chosen_story_is_edited_quietly_once_and_then_costs_no_call_until_it_changes() {
    let (state_dir, mut conn) = world(&["ABC-12"], true);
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
    let (state_dir, mut conn) = world(&["ABC-12"], true);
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
    let (state_dir, mut conn) = world(&["ABC-12"], true);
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
fn no_call_is_made_for_a_story_that_is_not_chosen_or_not_to_be_drawn() {
    let (state_dir, mut conn) = world(&["ABC-12", "ABC-20", "ABC-30"], true);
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
            lone("ABC-40", true, "indeterminate", "t1"),
        ],
    );
    let board = board_with(status_of("ABC-12", 7, "Open", "me-id"), 1);
    let said = follow(&state_dir, &conn, &board, &data);
    assert_eq!(said.len(), 1, "{said:?}");
}

#[test]
fn another_ones_status_comment_is_left_and_no_comment_of_yours_keeps_a_note_and_no_write() {
    let (state_dir, mut conn) = world(&["ABC-12"], true);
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
    let (state_dir, mut conn) = world(&["ABC-12"], true);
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
    let (state_dir, mut conn) = world(&["ABC-12"], false);
    let data = merged_story(&mut conn, "ABC-12", 7);
    assert_eq!(
        follow(&state_dir, &conn, &MockTicketBoard::new(), &data),
        Vec::<String>::new()
    );
}

#[test]
fn a_busy_comment_lock_means_no_call_and_no_note() {
    let (state_dir, mut conn) = world(&["ABC-12"], true);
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
    let chosen: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (state_dir, mut conn) = world(&chosen, true);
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
    let (state_dir, mut conn) = world(&["ABC-12", "ABC-13"], true);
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

#[test]
fn the_check_draws_a_chosen_story_once_and_the_old_merged_lines_leave_it_alone() {
    let (state_dir, mut conn) = world(&["ABC-30"], true);
    pull(&conn, 7, "ABC-31", true);
    let data = read(
        &mut conn,
        &[
            lone("ABC-30", true, "indeterminate", "t1"),
            json!({"key": "ABC-31", "title": "Sub", "url": "https://j.test/browse/ABC-31",
                "status": "Done", "category": "done", "subtask": true, "mine": true,
                "assignee": "Me", "updated": "t1",
                "parent": {"key": "ABC-30", "title": "The story"}}),
        ],
    );
    let board = board_with(status_of("ABC-31", 7, "Open", "me-id"), 1);
    let said = StoryLines {
        state_dir: &state_dir,
        now: 1_762_944_000,
    }
    .follow(&conn, &board, &data, None);
    assert_eq!(said, ["ABC-30: its status comment was brought up to date"]);
}
