//! A review lock someone dismissed by hand, or whose review or PR is gone, comes off the record at the next
//! sweep with no failure; a lock GitHub still shows active is dismissed once. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{answer, no_threads};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

/// The world with `first` answered before the rest; the PR is `pr_state`.
fn world(s: &Sandbox, first: Vec<Value>, pr_state: &str) {
    let mut answers = first;
    answers.extend([
        answer(
            &["api", &format!("{REVIEWS}/9001/dismissals")],
            &[],
            "{}".into(),
        ),
        answer(
            &["api", "repos/acme/orders/pulls/301"],
            &[],
            format!("{pr_state}\th301\tann\tmain\n"),
        ),
        answer(
            &["api", REVIEWS],
            &["event=REQUEST_CHANGES"],
            "9001\n".into(),
        ),
        answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
        answer(&["api", &format!("{REVIEWS}/9001")], &[], "ACTIVE\n".into()),
        answer(
            &["api", "repos/acme/orders/issues/301/comments"],
            &[],
            "7001\n".into(),
        ),
        no_threads(),
    ]);
    s.world(&json!({"answers": answers}).to_string());
}

fn review_is(state: &str) -> Value {
    answer(
        &["api", &format!("{REVIEWS}/9001"), "--jq"],
        &[],
        format!("{state}\n"),
    )
}

fn review_gone() -> Value {
    json!({"args": ["api", &format!("{REVIEWS}/9001"), "--jq"], "stdout": "",
        "stderr": "gh: Not Found (HTTP 404)", "code": 1})
}

fn dismissals(s: &Sandbox) -> usize {
    s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("9001/dismissals"))
        .count()
}

fn errors(s: &Sandbox) -> usize {
    s.prw(&["errors", "--json"]).json()["errors"]
        .as_array()
        .unwrap()
        .len()
}

/// A pass starts, then the world is `first` and the PR is `pr_state` when it ends: the end's code.
fn ended_with(first: Vec<Value>, pr_state: &str) -> (Sandbox, i32) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, vec![], "open");
    let started = s.prw_with(
        &[("PR_WATCH_BACKGROUND", "s1")],
        "",
        &["review", "start-pass", "orders", "301"],
    );
    assert_eq!(started.code, 0, "{}", started.err);
    world(&s, first, pr_state);
    let note = s.home().join("note.md");
    std::fs::write(&note, "Nothing outstanding.").unwrap();
    let end = s.prw_with(
        &[("PR_WATCH_BACKGROUND", "s1")],
        "",
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            note.to_str().unwrap(),
        ],
    );
    (s, end.code)
}

#[test]
fn a_lock_already_dismissed_is_dropped_and_not_dismissed_again() {
    let (s, code) = ended_with(vec![review_is("DISMISSED")], "open");
    assert_eq!(code, 0);
    assert_eq!(dismissals(&s), 0);
    assert_eq!(errors(&s), 0);
}

#[test]
fn a_lock_whose_review_is_gone_is_dropped() {
    let (s, code) = ended_with(vec![review_gone()], "open");
    assert_eq!(code, 0);
    assert_eq!(dismissals(&s), 0);
}

#[test]
fn a_lock_on_a_merged_pr_is_dropped() {
    let (s, code) = ended_with(vec![], "closed");
    assert_eq!(code, 0);
    assert_eq!(dismissals(&s), 0);
}

#[test]
fn a_lock_that_is_active_is_dismissed_once() {
    let (s, code) = ended_with(vec![], "open");
    assert_eq!(code, 0);
    // Under load `end-pass` answers before its posting program has dismissed: wait for it.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while dismissals(&s) == 0 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(dismissals(&s), 1);
}
