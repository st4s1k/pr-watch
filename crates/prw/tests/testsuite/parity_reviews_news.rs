//! Review news, end to end (dev/specs/rust-parity.md): what others say or do after your pass began is news once. A pass
//! that read the PR is for the next word only; the pass for news is not refused as a duplicate of the head.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, pass_201, CONFIG, T1, T1_10, T1_5};
use common::ticketworld::prompt;
use common::World;
use serde_json::{json, Value};

const SESSION: &str = "review-orders-201";

/// GitHub's world: PR 201 of ann, as `extra` changes it, and what a pass on it reads and posts.
fn world(w: &World, extra: Value) {
    let prs = [(201, node(201, "ann", "Fix a thing", extra))];
    let mut answers = vec![
        answer(
            &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
            &[],
            "201\n".into(),
        ),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            world_for(&prs).to_string(),
        ),
    ];
    answers.extend(pass_201());
    w.s.world(&json!({ "answers": answers }).to_string());
}

/// The state of PR 201 in prw's table.
fn state(w: &World) -> String {
    let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
    let row = list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == "orders#201")
        .cloned();
    row.expect("orders#201 kept")["state"]
        .as_str()
        .unwrap()
        .into()
}

fn said(at: &str) -> Value {
    json!({"comments": {"nodes": [{"id": "c1", "url": "https://github.com/acme/orders/pull/201#c1", "createdAt": at,
        "body": "I changed it, please look again.", "isMinimized": false,
        "author": {"login": "ann", "__typename": "User", "name": "Ann"}}]}})
}

fn as_session(w: &World, now: &str, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = now.into();
    w.run(
        &[
            ("PR_WATCH_BACKGROUND", SESSION),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        words,
    )
}

/// The pass on 201 as its session runs it: start, then end at the head with a comment verdict.
fn run_pass(w: &World, now: &str) {
    let start = as_session(w, now, &["review", "start-pass", "orders", "201"]);
    assert_eq!(start.code, 0, "start-pass: {}", start.err);
    let end = as_session(
        w,
        now,
        &[
            "review",
            "end-pass",
            "orders",
            "201",
            "--head",
            "h201",
            "--verdict",
            "comment",
        ],
    );
    assert_eq!(end.code, 0, "end-pass: {}", end.err);
}

#[test]
fn a_word_after_the_pass_began_starts_one_pass_for_it_and_the_same_word_no_second() {
    let w = World::new(CONFIG);
    world(&w, json!({}));
    check(&w, T1);
    run_pass(&w, T1);
    check(&w, T1_5);
    assert_eq!(
        state(&w),
        "waits_for_github",
        "the head is reviewed, nothing came since"
    );

    // ann answers at 10:03: news for the next pass
    world(&w, said("2026-11-02T10:03:00Z"));
    check(&w, T1_5);
    assert_eq!(state(&w), "in_review", "a pass for what came since");
    let words = prompt(&w, "rev", 1);
    assert!(
        words.contains("It is for what came since your review of h201: ann"),
        "{words}"
    );
    // it takes the head its earlier pass reviewed, without --full
    run_pass(&w, T1_5);

    // the same word is not news again: it came before this pass began (10:05)
    check(&w, T1_10);
    assert_eq!(state(&w), "waits_for_github", "once per news line");
}
