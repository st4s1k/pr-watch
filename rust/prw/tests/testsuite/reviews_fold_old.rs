//! A new review pass folds our older reviews on the PR away as outdated, right after its own lock is up: the earlier
//! locks and our earlier change requests that carry the AI footer and are dismissed or no longer counted. The new lock,
//! approvals, finding reviews, a review with no footer and a person's review stay. `prw` runs with the fake gh.
use crate::common;

use common::ghworld::answer;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
const HEAD: &str = "206fde1000000000000000000000000000000000";
const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";

fn review(id: u64, by: &str, state: &str, ours: bool, hidden: bool) -> Value {
    let body = if ours {
        format!("Reviewed.\n\n{SHORT}")
    } else {
        "Reviewed.".to_string()
    };
    json!({"id": format!("PRR_{id}"), "databaseId": id, "state": state, "body": body,
        "isMinimized": hidden, "author": {"login": by}})
}

/// A world where the new lock goes up (as 9001) when `lock` says so, and GitHub lists `reviews`.
fn world(lock: bool, reviews: Vec<Value>) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let mut answers = vec![
        answer(
            &["api", "repos/acme/orders/pulls/301"],
            &[],
            format!("open\t{HEAD}\tann\tmain\n"),
        ),
        answer(
            &["api", "graphql"],
            &["reviews(last: 100)"],
            json!({"data": {"repository": {"pullRequest": {"reviews": {"nodes": reviews}}}}})
                .to_string(),
        ),
        answer(&["api", "graphql"], &["minimizeComment"], "{}".into()),
    ];
    if lock {
        answers.insert(
            1,
            answer(
                &["api", REVIEWS],
                &["event=REQUEST_CHANGES"],
                "9001\n".into(),
            ),
        );
    }
    s.world(&json!({ "answers": answers }).to_string());
    s
}

fn start(s: &Sandbox) {
    let run = s.prw_with(
        &[
            ("PR_WATCH_BACKGROUND", "s1"),
            ("PRW_NOW", "2026-11-05T10:00:00Z"),
        ],
        "",
        &["review", "start-pass", "orders", "301"],
    );
    let _ = run;
}

fn hidden(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("minimizeComment"))
        .map(|call| call.rsplit("id=").next().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_new_pass_folds_the_earlier_locks_and_dismissed_requests_and_nothing_else() {
    let s = world(
        true,
        vec![
            review(50620, "me", "DISMISSED", true, false),
            review(50621, "me", "COMMENTED", true, false),
            review(50622, "me", "DISMISSED", true, false),
            review(50634, "me", "DISMISSED", true, false),
            review(50635, "me", "APPROVED", true, false),
            review(9001, "me", "CHANGES_REQUESTED", true, false),
        ],
    );
    start(&s);
    assert_eq!(hidden(&s), ["PRR_50620", "PRR_50622", "PRR_50634"]);
}

#[test]
fn an_older_request_that_github_no_longer_counts_is_folded_and_the_rest_stay() {
    let s = world(
        true,
        vec![
            review(100, "me", "CHANGES_REQUESTED", true, false),
            review(101, "me", "CHANGES_REQUESTED", false, false),
            review(102, "ann", "DISMISSED", true, false),
            review(103, "me", "DISMISSED", true, true),
            review(9001, "me", "CHANGES_REQUESTED", true, false),
        ],
    );
    start(&s);
    // 101 has no footer, 102 is a person's, 103 is folded already, 9001 is the new lock
    assert_eq!(hidden(&s), ["PRR_100"]);
}

#[test]
fn nothing_is_folded_when_the_new_lock_did_not_go_up() {
    let s = world(false, vec![review(50620, "me", "DISMISSED", true, false)]);
    start(&s);
    assert!(hidden(&s).is_empty(), "{:?}", s.gh_calls());
}
