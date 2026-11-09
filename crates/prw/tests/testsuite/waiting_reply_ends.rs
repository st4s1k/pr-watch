//! A reply that waits ends when its thread is gone, or resolved, or its PR is merged; one behind a newer teammate
//! comment holds only itself; a failure on the network stops the loop. A push note GitHub did not take stays kept and
//! the next check posts it. `prw` runs as a program with real git and the fake gh logging every call.
use crate::common;

use common::ghworld::answer;
use common::gitworld::{picture, remote, send, stage};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const OLD: &str = "2020-01-01T00:00:00Z";
const NEWER: &str = "2099-01-01T00:00:00Z";
const THREADS: [&str; 3] = ["t-1", "t-2", "t-3"];
const POST: &str = "addPullRequestReviewThreadReply";

/// What the read of `thread` just before its post gives.
fn read(thread: &str, node: Value) -> Value {
    answer(
        &["api", "graphql"],
        &["node(id: $thread)", &format!("thread={thread}")],
        json!({"data": {"node": node}}).to_string(),
    )
}

fn quiet() -> Value {
    json!({"isResolved": false, "comments": {"nodes": [
        {"createdAt": OLD, "author": {"login": "ann"}}]}})
}

/// The world: the first thread reads as `first`, the other two are quiet; every post is taken unless `post_first`.
fn world(s: &Sandbox, first: Value, post_first: Option<Value>) {
    let mut answers = vec![
        read("t-1", first),
        read("t-2", quiet()),
        read("t-3", quiet()),
    ];
    answers.extend(post_first);
    answers.push(answer(&["api", "graphql"], &[POST], "{}".into()));
    s.world(&json!({ "answers": answers }).to_string());
}

fn three_threads(head: &str) -> Value {
    let say = |id: &str| json!({"id": id, "by": "ann", "name": "Ann", "path": "b.txt", "line": 1, "body": "why?"});
    picture(head, json!({"threads": THREADS.map(say)}))
}

/// Three replies written for PR 167 and a fix staged and pushed, which makes them due.
fn pushed(s: &Sandbox) {
    s.config(CONFIG);
    let remote = remote(s);
    send(s, vec![three_threads(&remote.head)]);
    for thread in THREADS {
        let run = s.prw(&[
            "reply",
            "orders",
            "167",
            thread,
            &format!("Done in {thread}."),
        ]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    stage(s, "fix.txt", "the fix\n");
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "pushed");
}

fn posts(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains(POST))
        .collect()
}

fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

fn count(s: &Sandbox, sql: &str) -> i64 {
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn rows(s: &Sandbox, thread: &str) -> i64 {
    count(
        s,
        &format!("SELECT count(*) FROM replies WHERE thread = '{thread}'"),
    )
}

fn the_other_two_went_up(s: &Sandbox) {
    let posted = posts(s);
    assert_eq!(posted.len(), 2, "{posted:?}");
    assert!(
        posted[0].contains("thread=t-2") && posted[1].contains("thread=t-3"),
        "{posted:?}"
    );
}

#[test]
fn a_gone_thread_is_dropped_and_the_replies_after_it_go_up_in_the_same_check() {
    let s = Sandbox::new(PRW);
    world(&s, Value::Null, None);
    pushed(&s);
    the_other_two_went_up(&s);
    assert_eq!(rows(&s, "t-1"), 0);
    assert!(
        actions(&s).contains("orders#167: reply in t-1 dropped"),
        "{}",
        actions(&s)
    );
}

#[test]
fn a_resolved_thread_is_dropped_and_the_replies_after_it_go_up_in_the_same_check() {
    let s = Sandbox::new(PRW);
    world(
        &s,
        json!({"isResolved": true, "comments": {"nodes": []}}),
        None,
    );
    pushed(&s);
    the_other_two_went_up(&s);
    assert_eq!(rows(&s, "t-1"), 0);
    assert!(
        actions(&s).contains("it is resolved on GitHub"),
        "{}",
        actions(&s)
    );
}

#[test]
fn a_newer_teammate_comment_holds_only_its_own_reply() {
    let s = Sandbox::new(PRW);
    let newer = json!({"isResolved": false, "comments": {"nodes": [
        {"createdAt": NEWER, "author": {"login": "ann"}}]}});
    world(&s, newer, None);
    pushed(&s);
    the_other_two_went_up(&s);
    assert_eq!(rows(&s, "t-1"), 1, "it waits for a new word");
    assert!(
        actions(&s).contains("a reply waits: ann commented after"),
        "{}",
        actions(&s)
    );
}

#[test]
fn a_network_failure_on_the_first_reply_stops_the_loop() {
    let s = Sandbox::new(PRW);
    let down = json!({"args": ["api", "graphql"], "has": [POST, "thread=t-1"], "stdout": "",
        "stderr": "error connecting to api.github.com", "code": 1});
    world(&s, quiet(), Some(down));
    pushed(&s);
    let calls: Vec<String> = s.gh_calls().iter().map(|call| call.join(" ")).collect();
    assert!(
        calls.iter().all(|call| !call.contains("thread=t-2")),
        "{calls:?}"
    );
    assert_eq!(rows(&s, "t-1") + rows(&s, "t-2") + rows(&s, "t-3"), 3);
}

/// PR 167 with a reply written, fixes staged (Auto-push off) with a push note, and an old posted reply.
fn unsent(s: &Sandbox) -> String {
    s.config(CONFIG);
    let remote = remote(s);
    s.world(&json!({"answers": []}).to_string());
    send(s, vec![three_threads(&remote.head)]);
    let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
    assert_eq!(off.code, 0, "{}", off.err);
    let run = s.prw(&["reply", "orders", "167", "t-1", "Done."]);
    assert_eq!(run.code, 0, "{}", run.err);
    stage(s, "fix.txt", "the fix\n");
    let note = s.home().join("note.md");
    std::fs::write(&note, "1. Fixed it.\n").unwrap();
    let run = s.prw(&[
        "fixes-staged",
        "orders",
        "167",
        "--note",
        &note.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(run.json()["outcome"], "staged", "{}", run.err);
    assert_eq!(count(s, "SELECT count(*) FROM staged"), 1);
    assert_eq!(
        count(
            s,
            "SELECT count(*) FROM serve WHERE name = 'note:push_note:orders#167'"
        ),
        1
    );
    remote.head
}

#[test]
fn a_merged_pr_has_no_unposted_reply_staged_row_or_push_note_after_its_end_move() {
    let s = Sandbox::new(PRW);
    let head = unsent(&s);
    send(&s, vec![picture(&head, json!({"merged": true}))]);
    assert_eq!(rows(&s, "t-1"), 0);
    assert_eq!(count(&s, "SELECT count(*) FROM staged"), 0);
    assert_eq!(
        count(
            &s,
            "SELECT count(*) FROM serve WHERE name LIKE 'note:push_note%'"
        ),
        0
    );
}

#[test]
fn a_pr_that_ended_before_is_cleared_at_the_next_check() {
    let s = Sandbox::new(PRW);
    let head = unsent(&s);
    send(&s, vec![picture(&head, json!({"merged": true}))]);
    // rows an older build left behind
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute("INSERT INTO replies (key, thread, body, at, status) VALUES ('orders#167', 't-2', 'x', 1, 1)", []).unwrap();
    db.execute(
        "INSERT INTO staged (key, folder, head, at) VALUES ('orders#167', '/x', 'h', 1)",
        [],
    )
    .unwrap();
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(rows(&s, "t-2"), 0);
    assert_eq!(count(&s, "SELECT count(*) FROM staged"), 0);
    assert!(posts(&s).is_empty(), "{:?}", s.gh_calls());
}

#[test]
fn prune_leaves_no_reply_or_staged_row_of_a_forgotten_key() {
    let s = Sandbox::new(PRW);
    let head = unsent(&s);
    send(&s, vec![picture(&head, json!({"merged": true}))]);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute("INSERT INTO replies (key, thread, body, at, status) VALUES ('orders#167', 't-2', 'x', 1, 2)", []).unwrap();
    db.execute(
        "INSERT INTO staged (key, folder, head, at) VALUES ('orders#167', '/x', 'h', 1)",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE states SET since = 1 WHERE tbl = 'pr' AND key = 'orders#167'",
        [],
    )
    .unwrap();
    drop(db);
    let run = s.prw(&["daily"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        count(&s, "SELECT count(*) FROM replies WHERE key = 'orders#167'"),
        0
    );
    assert_eq!(
        count(&s, "SELECT count(*) FROM staged WHERE key = 'orders#167'"),
        0
    );
}

const NOTE_POST: &str = "issues/167/comments";

fn note_posts(s: &Sandbox) -> usize {
    s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains(NOTE_POST))
        .count()
}

/// A push that lands with a note, GitHub taking the note's comment only after `refused` calls of it.
fn note_pushed(s: &Sandbox, take_it: bool) -> String {
    s.config(CONFIG);
    let remote = remote(s);
    let no = json!({"args": ["api", "-X", "POST"], "has": [NOTE_POST], "stdout": "", "stderr": "HTTP 502", "code": 1});
    let yes = answer(&["api", "-X", "POST"], &[NOTE_POST], "{}".into());
    s.world(&json!({"answers": [if take_it { yes } else { no }]}).to_string());
    send(s, vec![picture(&remote.head, json!({}))]);
    stage(s, "fix.txt", "the fix\n");
    let note = s.home().join("note.md");
    std::fs::write(&note, "1. Fixed it.\n").unwrap();
    let run = s.prw(&[
        "fixes-staged",
        "orders",
        "167",
        "--note",
        &note.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(run.json()["outcome"], "pushed", "{}", run.err);
    remote.head
}

#[test]
fn a_failed_note_post_keeps_the_note_and_the_next_check_posts_it_once() {
    let s = Sandbox::new(PRW);
    let head = note_pushed(&s, false);
    assert_eq!(note_posts(&s), 1);
    assert_eq!(
        count(
            &s,
            "SELECT count(*) FROM serve WHERE name = 'note:push_note:orders#167'"
        ),
        1
    );

    let yes = answer(&["api", "-X", "POST"], &[NOTE_POST], "{}".into());
    let mut world = common::ghworld::before_a_push(&[167]);
    world.insert(0, yes);
    let mine = common::ghworld::mine(167, (&head, common::gitworld::BRANCH, "main"), "clean");
    common::ghworld::open_prs_with(&s, &[mine], world);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(note_posts(&s), 2, "{:?}", s.gh_calls());
    assert_eq!(
        count(
            &s,
            "SELECT count(*) FROM serve WHERE name LIKE 'note:push_note%'"
        ),
        0
    );
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(note_posts(&s), 2, "a posted note is not posted twice");
}

#[test]
fn a_posted_note_is_gone_and_is_not_posted_twice() {
    let s = Sandbox::new(PRW);
    note_pushed(&s, true);
    assert_eq!(note_posts(&s), 1);
    assert_eq!(
        count(
            &s,
            "SELECT count(*) FROM serve WHERE name LIKE 'note:push_note%'"
        ),
        0
    );
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(note_posts(&s), 1);
}

#[test]
fn a_reply_found_already_posted_leaves_no_unsure_note() {
    let s = Sandbox::new(PRW);
    let mine = json!({"isResolved": false, "comments": {"nodes": [
        {"createdAt": OLD, "author": {"login": "ann"}}, {"createdAt": NEWER, "author": {"login": "me"}}]}});
    world(&s, mine, None);
    s.config(CONFIG);
    let remote = remote(&s);
    send(&s, vec![three_threads(&remote.head)]);
    let run = s.prw(&["reply", "orders", "167", "t-1", "Done in t-1."]);
    assert_eq!(run.code, 0, "{}", run.err);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT INTO serve (name, value) VALUES ('note:reply-unsure:orders#167/t-1', '1')",
        [],
    )
    .unwrap();
    drop(db);
    stage(&s, "fix.txt", "the fix\n");
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "pushed");
    assert_eq!(rows(&s, "t-1"), 0);
    assert_eq!(
        count(
            &s,
            "SELECT count(*) FROM serve WHERE name LIKE 'note:reply-unsure%'"
        ),
        0
    );
}
