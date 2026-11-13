//! A teammate's reply in a thread we answered is shown with who and when, told once, waits for a read before a reply
//! is drafted, and lapses an old word; `prw not-mine` takes a comment's id.
use crate::common;

use crate::fix::pr_fix::{github, prw, CONFIG, FIX, T0, T10};
use common::gitworld::remote;
use common::{wait, World};
use serde_json::{json, Value};

const LATER: &str = "2026-12-01T10:00:00Z";
const REPLY_AT: &str = "2026-11-02T10:30:00Z";

fn say(id: u64, by: &str, body: &str, at: &str) -> Value {
    json!({"databaseId": id, "author": {"login": by, "name": by.to_uppercase()}, "body": body,
        "url": format!("https://github.com/acme/orders/pull/167#c{id}"), "createdAt": at})
}

/// Thread `t-1` with the comments `says`, oldest first.
fn thread(says: Vec<Value>) -> Value {
    json!({"id": "t-1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
        "comments": {"nodes": [says[0].clone()]}, "last": {"nodes": says}})
}

fn then_check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn told(w: &World, text: &str) -> usize {
    std::fs::read_to_string(w.log("fix"))
        .unwrap_or_default()
        .matches(text)
        .count()
}

/// A start can fail and only be logged; the watcher checks again at each interval, up to three times. So does this.
fn fix_session_runs_after_checks(w: &World) -> bool {
    (0..3).any(|_| {
        then_check(w, T10);
        let ends = std::time::Instant::now() + std::time::Duration::from_secs(40);
        while std::time::Instant::now() < ends {
            if w.session(FIX).is_some() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        false
    })
}

fn fix_session_lines(w: &World) -> String {
    std::fs::read_to_string(w.s.state().join("actions.log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("fix session"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn answered_world() -> (World, crate::common::gitworld::Remote) {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    then_check(&w, T0);
    let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    assert!(
        fix_session_runs_after_checks(&w),
        "the fix session runs; actions.log: {}",
        fix_session_lines(&w)
    );
    (w, remote)
}

fn with_thread(w: &World, remote: &crate::common::gitworld::Remote, says: Vec<Value>) {
    github(
        w,
        remote,
        json!({"reviewThreads": {"nodes": [thread(says)]}}),
    );
}

#[test]
fn a_reply_in_an_answered_thread_is_shown_told_once_and_waits_for_a_read() {
    let (w, remote) = answered_world();
    let first = say(101, "cy", "Nit: Boolean", "2026-11-02T09:00:00Z");
    with_thread(&w, &remote, vec![first.clone()]);
    then_check(&w, T10);
    let word = prw(
        &w,
        T10,
        &["settled", "orders", "167", "t-1", "no-change", "kept"],
    );
    assert_eq!(word.code, 0, "{}", word.err);
    let mine = say(102, "me", "Kept as it is.", "2026-11-02T10:00:00Z");
    let reply = say(103, "cy", "Could you link the rule?", REPLY_AT);
    with_thread(&w, &remote, vec![first, mine, reply]);
    then_check(&w, LATER);
    assert!(
        wait(|| told(&w, "Could you link the rule?") > 0),
        "the reply is told"
    );
    then_check(&w, LATER);
    assert_eq!(told(&w, "Could you link the rule?"), 1, "told twice");
    let open = prw(&w, LATER, &["open", "orders", "167"]);
    assert!(
        open.out.contains(&format!("103 CY at {REPLY_AT}")),
        "{}",
        open.out
    );
    assert!(
        open.out.contains("Could you link the rule?"),
        "{}",
        open.out
    );
    let draft = prw(&w, LATER, &["reply", "orders", "167", "t-1", "x"]);
    assert_ne!(draft.code, 0, "a reply on an unread comment is drafted");
    assert!(draft.err.contains("not read"), "{}", draft.err);
    let ack = prw(&w, LATER, &["ack", "orders", "167", "t-1"]);
    assert_eq!(ack.code, 0, "{}", ack.err);
    let draft = prw(&w, LATER, &["reply", "orders", "167", "t-1", "x"]);
    assert_eq!(draft.code, 0, "{}", draft.err);
}

fn kept_word(w: &World) -> String {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT value FROM serve WHERE name = 'note:said:orders#167/t-1'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn not_mine_takes_a_comment_id() {
    for id in ["103", "c103"] {
        let (w, remote) = answered_world();
        let says = vec![
            say(101, "cy", "Nit: Boolean", "2026-11-02T09:00:00Z"),
            say(103, "cy", "Could you link the rule?", REPLY_AT),
        ];
        with_thread(&w, &remote, says);
        then_check(&w, T10);
        let run = prw(
            &w,
            T10,
            &[
                "settled",
                "orders",
                "167",
                id,
                "not-mine",
                "the ticket's session has it",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(kept_word(&w), "not changed: the ticket's session has it");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let replies: i64 = db
            .query_row("SELECT count(*) FROM replies", [], |row| row.get(0))
            .unwrap();
        assert_eq!(replies, 0, "nothing drafted for GitHub");
    }
}
