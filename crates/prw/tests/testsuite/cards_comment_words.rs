//! A teammate's comment on a PR of yours reaches the page with its text, so the row shows its first line; a comment
//! that is only a suggestion block or code still has one. The card's heading follows its items: it says "Ready to
//! merge" only when none is left. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{node, open_prs};
use common::gitworld::TITLE;
use common::server::Server;
use common::World;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": false}}"#;

fn thread(id: &str, body: &str) -> Value {
    let say = json!({"author": {"login": "lena", "name": "lena"}, "body": body,
        "url": "https://github.com/acme/orders/pull/167#r1", "createdAt": "2026-11-02T09:00:00Z"});
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 387,
        "comments": {"nodes": [say.clone()]}, "last": {"nodes": [say]}})
}

fn card(bodies: &[&str]) -> Value {
    card_with(bodies, json!({}))
}

/// The card of #167 with a thread for each of `bodies` and the node's `extra` fields.
fn card_with(bodies: &[&str], extra: Value) -> Value {
    let w = World::new(CONFIG);
    let threads: Vec<Value> = bodies
        .iter()
        .enumerate()
        .map(|(n, body)| thread(&format!("t-{n}"), body))
        .collect();
    let mut fields = json!({"headRefOid": "h167", "reviewThreads": {"nodes": threads}});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    open_prs(&w.s, &[(167, node(167, "me", TITLE, fields))]);
    let run = w.run(&[], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&w.s, &[]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    status["myPrs"][0].clone()
}

#[test]
fn a_comment_reaches_the_page_with_its_text_and_a_suggestion_or_code_has_a_first_line() {
    let shown = card(&[
        "Rename it.\nIt lies.",
        "```suggestion\nlet x = 1;\n```",
        "```rust\n  let y = 2;\n```",
        "Use this:\n```suggestion\nlet z = 3;\n```",
    ]);
    let threads = shown["fromReviewers"]["threads"].as_array().unwrap();
    let first = |n: usize| {
        threads[n]["comments"][0]["text"]
            .as_str()
            .unwrap_or("none")
            .to_string()
    };
    let words = |n: usize| threads[n]["words"].as_str().unwrap_or("none").to_string();
    assert_eq!(
        first(0),
        "Rename it.\nIt lies.",
        "the page reads `text`: {threads:?}"
    );
    assert_eq!(words(0), "Rename it.");
    assert_eq!(words(1), "Suggested change: let x = 1;");
    assert_eq!(words(2), "let y = 2;");
    assert_eq!(words(3), "Use this:");
}

#[test]
fn the_heading_says_not_ready_while_an_item_is_amber_or_running() {
    // no private review of this head, and no approval: two items
    let shown = card(&[]);
    let items: Vec<&str> = shown["ready"]["line"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["kind"].as_str().unwrap())
        .collect();
    assert_eq!(items, ["unreviewed", "approval"]);
    assert_eq!(shown["ready"]["line"]["state"], "not");
    assert_eq!(shown["ready"]["line"]["left"], 2);
}

fn line(card: &Value) -> (String, u64) {
    let line = &card["ready"]["line"];
    (
        line["state"].as_str().unwrap().into(),
        line["left"].as_u64().unwrap(),
    )
}

fn review(by: &str, state: &str) -> Value {
    json!({"author": {"login": by}, "state": state, "commit": {"oid": "h167"},
        "url": "https://github.com/acme/orders/pull/167#pullrequestreview-1"})
}

fn failing(name: &str) -> Value {
    json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED", "conclusion": "FAILURE",
        "completedAt": "2026-11-02T08:00:00Z", "isRequired": true})
}

#[test]
fn the_line_counts_each_open_comment_and_each_failing_check_and_says_not_ready() {
    // four open comments, no private review of this head, no approval: 1 + 4 + 1
    let shown = card(&["a", "b", "c", "d"]);
    assert_eq!(line(&shown), ("not".to_string(), 6));
    // reviewed by you, two required checks failing, no approval: 2 + 1
    let mine = review("me", "COMMENTED");
    let rollup = json!({"totalCount": 2, "nodes": [{"commit": {"statusCheckRollup": {"contexts":
        {"nodes": [failing("build"), failing("lint")]}}}}]});
    let shown = card_with(
        &[],
        json!({"reviews": {"nodes": [mine]}, "commits": rollup}),
    );
    assert_eq!(line(&shown), ("not".to_string(), 3));
}

#[test]
fn only_a_teammates_approval_left_says_review_and_nothing_left_says_ready() {
    let mine = review("me", "COMMENTED");
    let shown = card_with(&[], json!({"reviews": {"nodes": [mine.clone()]}}));
    assert_eq!(line(&shown), ("review".to_string(), 1), "{shown:#}");
    let approved = review("lena", "APPROVED");
    let shown = card_with(&[], json!({"reviews": {"nodes": [mine, approved]}}));
    assert_eq!(line(&shown), ("ready".to_string(), 0), "{shown:#}");
}
