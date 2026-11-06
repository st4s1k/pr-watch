//! A fix session does not work beside the ticket's own session. While your session holds the ticket, Throw away and Keep
//! clean the copy and move the PR on but start no fix session (it starts once the hold goes; the card's start word
//! still starts one), a fix session that runs hears no new item, and `prw not-mine` hands a comment back by its id.
use crate::common;

use crate::claimed_ticket::{clone_on, yours};
use crate::fix_start_fails::{check, dirty, FIXING};
use crate::pr_fix::{github, prw, CONFIG, FIX, T0, T10};
use common::gitworld::{git, kept, remote};
use common::server::Server;
use common::{wait, World};
use serde_json::{json, Value};

/// A day after the presses: the 10 minutes of the new row are over.
const LATER: &str = "2026-12-01T10:00:00Z";
const HELD: &str = "ORD-5 void flag";

fn press(server: &Server, what: &str) -> Value {
    let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what});
    server.api("POST", "/api/action", &body).json()
}

fn then_check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn thread(id: &str, body: &str) -> Value {
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
        "comments": {"nodes": [{"author": {"login": "cy", "name": "CY"}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
}

#[test]
fn throw_away_under_your_session_cleans_and_moves_on_and_starts_the_fix_session_once_it_ends() {
    let (w, _, folder) = dirty();
    for _ in 0..3 {
        check(&w);
    }
    assert_eq!(kept(&w.s, FIXING)["state"], "your_call");
    let held = yours(&w, HELD, &w.folder("elsewhere"));
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "throw");
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert!(said["message"].as_str().unwrap().contains(HELD), "{said}");
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing", "moved on");
    assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    then_check(&w, LATER);
    assert!(
        w.sessions().is_empty(),
        "the hold stands: {:?}",
        w.sessions()
    );
    std::fs::remove_file(held).unwrap();
    then_check(&w, LATER);
    assert!(w.session(FIX).is_some(), "it starts once the hold is gone");
}

#[test]
fn keep_under_your_session_keeps_the_changes_and_starts_the_fix_session_once_it_ends() {
    let (w, _, folder) = dirty();
    let held = yours(&w, HELD, &w.folder("elsewhere"));
    check(&w); // the picture knows the teammate's push; the hold keeps the session away
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "keep");
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert!(said["message"].as_str().unwrap().contains(HELD), "{said}");
    assert_eq!(
        git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
        "b.txt"
    );
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    std::fs::remove_file(held).unwrap();
    check(&w);
    assert!(w.session(FIX).is_some(), "it starts once the hold is gone");
}

#[test]
fn the_start_word_starts_a_fix_session_under_your_session_all_the_same() {
    let (w, _, _) = dirty();
    yours(&w, HELD, &w.folder("elsewhere"));
    let run = w.s.prw(&["checkout-throw", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "start");
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert!(w.session(FIX).is_some(), "{:?}", w.sessions());
}

#[test]
fn a_fix_session_that_runs_hears_no_new_comment_while_your_session_holds_the_ticket() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    then_check(&w, T0);
    let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    then_check(&w, T10);
    assert!(wait(|| w.session(FIX).is_some()), "the fix session runs");
    let held = yours(&w, HELD, &w.folder("elsewhere"));
    let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?"), thread("t-3", "new one?")]});
    github(&w, &remote, json!({"reviewThreads": threads}));
    then_check(&w, LATER);
    std::thread::sleep(std::time::Duration::from_millis(700));
    let log = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
    assert!(!log.contains("new one?"), "told under the hold: {log}");
    std::fs::remove_file(held).unwrap();
    then_check(&w, LATER);
    assert!(
        wait(|| std::fs::read_to_string(w.log("fix")).is_ok_and(|log| log.contains("new one?"))),
        "told once the hold is gone"
    );
}

#[test]
fn not_mine_hands_a_comment_back_by_its_id_with_no_public_reply() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    then_check(&w, T0);
    let run = prw(
        &w,
        T10,
        &[
            "not-mine",
            "orders",
            "167",
            "the ticket's session has it",
            "t-1",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("t-1"), "{}", run.out);
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let said: String = db
        .query_row(
            "SELECT value FROM serve WHERE name = 'note:said:orders#167/t-1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(said, "not changed: the ticket's session has it");
    let replies: i64 = db
        .query_row("SELECT count(*) FROM replies", [], |row| row.get(0))
        .unwrap();
    assert_eq!(replies, 0, "nothing drafted for GitHub");
    let none = prw(&w, T10, &["not-mine", "orders", "167", "why", "t-9"]);
    assert_ne!(none.code, 0);
}

/// The kept read of your tickets: ORD-5 is a subtask of the story "UPL-018: ...", whose number names the session the
/// ticket board opens for it ("UPL-018-orders").
fn story_read(w: &World) {
    w.s.prw(&["state", "list", "pr", "--json"]); // opens the db, with its tables
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let read = json!({"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-018: Upload"}}], "family": []});
    db.execute(
        "INSERT OR REPLACE INTO serve (name, value) VALUES ('tickets-read', ?1)",
        [read.to_string()],
    )
    .unwrap();
}

#[test]
fn a_session_the_board_named_for_the_story_keeps_the_hold_when_it_changes_branch() {
    let (w, _, _) = dirty();
    for _ in 0..3 {
        check(&w);
    }
    story_read(&w);
    let clone = clone_on(&w, "feature/API-9");
    let held = yours(&w, "UPL-018-orders", &clone);
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "throw");
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    git(&w.s, &clone, &["checkout", "-q", "-b", "feature/API-10"]);
    then_check(&w, LATER);
    assert!(
        w.sessions().is_empty(),
        "held on the other branch: {:?}",
        w.sessions()
    );
    std::fs::remove_file(held).unwrap();
    then_check(&w, LATER);
    assert!(
        w.session(FIX).is_some(),
        "it starts once the session is gone"
    );
}

#[test]
fn a_comment_the_session_gave_a_word_is_not_told_again_with_the_next_item() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    then_check(&w, T0);
    let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    then_check(&w, T10);
    assert!(wait(|| w.session(FIX).is_some()), "the fix session runs");
    for (id, word) in [("t-1", "not changed"), ("t-2", "your call")] {
        let said = prw(
            &w,
            T10,
            &[
                "comment",
                "orders",
                "167",
                id,
                word,
                "the ticket's session has it",
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);
    }
    let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?"), thread("t-3", "new one?")]});
    github(&w, &remote, json!({"reviewThreads": threads}));
    then_check(&w, LATER);
    assert!(
        wait(|| std::fs::read_to_string(w.log("fix")).is_ok_and(|log| log.contains("new one?"))),
        "the new comment is told"
    );
    let log = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
    assert!(
        !log.contains("why?") && !log.contains("and this?"),
        "told again: {log}"
    );
}

fn card(server: &Server) -> Value {
    let said = server.api("GET", "/api/status", &json!({}));
    assert_eq!(said.code, 200, "{}", said.body);
    said.json()["myPrs"]
        .as_array()
        .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
        .unwrap_or_else(|| panic!("no PR 167 in {}", said.body))
}

#[test]
fn the_cards_comment_lines_name_your_session_while_it_holds_the_ticket_not_the_idle_fix_session() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    then_check(&w, T0);
    let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    then_check(&w, T10);
    assert!(wait(|| w.session(FIX).is_some()), "the fix session runs");
    let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?")]});
    github(&w, &remote, json!({"reviewThreads": threads}));
    then_check(&w, LATER);
    let server = Server::start(&w.s, &[("PRW_NOW", LATER)]);
    let before = card(&server);
    assert_eq!(before["thread"]["owners"]["c1"]["who"], FIX, "{before}");

    // your session takes the ticket: the comments are its round now
    let held = yours(&w, HELD, &w.folder("elsewhere"));
    let after = card(&server);
    for label in ["c1", "c2"] {
        let owner = &after["thread"]["owners"][label];
        assert_eq!(owner["who"], HELD, "{label}: {after}");
        assert_eq!(owner["kind"], "holds", "{label}: {owner}");
        assert_eq!(owner["comment"], true, "{label}: {owner}");
    }
    std::fs::remove_file(held).unwrap();
    let gone = card(&server);
    server.stop();
    assert_eq!(gone["thread"]["owners"]["c1"]["who"], FIX, "{gone}");
}
