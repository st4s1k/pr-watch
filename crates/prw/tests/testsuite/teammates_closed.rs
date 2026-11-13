//! A teammate's comment you closed here is closed: the card's Mark (Done or Not relevant) and a posted "not changed"
//! reply take it out of the card, its count and the PR's state, also for a review's own text that only comments (GitHub
//! can neither resolve it nor take a reply under it). `prw` runs as a program with the fake gh.
use crate::common;

use crate::fix::pr_fix::{prw, T0, T10, T9};
use common::ghworld::{node, open_prs};
use common::gitworld::kept;
use common::server::Server;
use common::World;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
/// A review's own text as GitHub numbers it (the base64 of `017:PullRequestReview7001`).
const REVIEW: &str = "MDE3OlB1bGxSZXF1ZXN0UmV2aWV3NzAwMQ==";
const TEXT: &str = "Please add a test for the empty case before this merges.";

/// Your PR #167 with ann's review text in state COMMENTED, the only thing that waits.
fn world() -> World {
    let w = World::new(CONFIG);
    let review = json!({"id": REVIEW, "state": "COMMENTED", "body": TEXT,
        "url": "https://github.com/acme/orders/pull/167#pullrequestreview-7001",
        "submittedAt": "2026-11-01T10:00:00Z", "createdAt": "2026-11-01T10:00:00Z",
        "author": {"login": "ann", "__typename": "User"}, "commit": {"oid": "h167"}});
    let fields = json!({"comments": {"nodes": []}, "reviews": {"nodes": [review]}});
    open_prs(
        &w.s,
        &[(167, node(167, "me", "ORD-5 Add the thing", fields))],
    );
    check(&w);
    w
}

fn check(w: &World) {
    let run = w.run(&[], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn from_reviewers(server: &Server) -> Value {
    let said = server.api("GET", "/api/status", &json!({}));
    assert_eq!(said.code, 200, "{}", said.body);
    said.json()["myPrs"][0]["fromReviewers"].clone()
}

fn mark(server: &Server, mark: &str) {
    let said = server.api(
        "POST",
        "/api/teamcomments/mark",
        &json!({"repo": "orders", "pr": 167, "id": REVIEW, "mark": mark}),
    );
    assert_eq!(said.code, 200, "{}", said.body);
    assert_eq!(said.json()["ok"], true, "{}", said.body);
}

#[test]
fn mark_done_or_not_relevant_closes_the_comment_in_the_card_and_its_count() {
    for word in ["done", "not relevant"] {
        let w = world();
        let server = Server::start(&w.s, &[]);
        assert_eq!(from_reviewers(&server)["count"], 1);
        mark(&server, word);
        let after = from_reviewers(&server);
        assert_eq!(after["count"], 0, "{word}: {after}");
        assert_eq!(after["threads"][0]["mark"], word, "{after}");
        server.stop();
    }
}

#[test]
fn left_as_is_and_a_mark_taken_off_leave_the_comment_open() {
    let w = world();
    let server = Server::start(&w.s, &[]);
    mark(&server, "left as is");
    assert_eq!(from_reviewers(&server)["count"], 1);
    mark(&server, "done");
    assert_eq!(from_reviewers(&server)["count"], 0);
    mark(&server, "");
    assert_eq!(from_reviewers(&server)["count"], 1);
    server.stop();
}

#[test]
fn a_comment_marked_done_no_longer_keeps_the_pr_in_fixing() {
    let w = world();
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    let server = Server::start(&w.s, &[]);
    mark(&server, "done");
    settle_in_fixing(&w);
    server.stop();
}

/// With Auto-fix on, the checks after the 10 minutes a PR in Fixing waits: nothing is open any more, so it leaves Fixing.
fn settle_in_fixing(w: &World) {
    common::auto_on(&w.s, "orders#167");
    for now in [T0, T9, T10] {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
}

/// Your session said "not changed" on the review text with a reply; `posted`: the reply went up (the stored row says so).
fn not_changed(w: &World, posted: bool) {
    let said = w.s.prw(&[
        "settled",
        "orders",
        "167",
        REVIEW,
        "no-change",
        "the empty case is in the head",
        "--reply",
        "The empty case is tested in the head.",
    ]);
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    if posted {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute("UPDATE replies SET status = 2 WHERE key = 'orders#167'", [])
            .unwrap();
        db.execute(
            "INSERT INTO serve (name, value) VALUES (?1, '2026-11-02T10:09:00Z')",
            [format!("note:reply-posted-at:orders#167/{REVIEW}")],
        )
        .unwrap();
    }
}

#[test]
fn a_posted_not_changed_reply_settles_a_comment_that_only_comments() {
    let w = world();
    let server = Server::start(&w.s, &[]);
    not_changed(&w, true);
    check(&w);
    let after = from_reviewers(&server);
    assert_eq!(after["count"], 0, "{after}");
    assert_eq!(after["threads"][0]["noted"], true, "{after}");
    settle_in_fixing(&w);
    server.stop();
}

#[test]
fn a_not_changed_reply_not_posted_yet_leaves_the_comment_open() {
    let w = world();
    let server = Server::start(&w.s, &[]);
    not_changed(&w, false);
    check(&w);
    assert_eq!(from_reviewers(&server)["count"], 1);
    server.stop();
}
