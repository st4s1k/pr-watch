//! A reviewing lock a pass could not take off is tried again at each check, and while GitHub still refuses it is one
//! error in Errors ("reviewing lock still on after one more try"), naming the PR; once it is off the error works
//! again. `prw` runs as a program with the fake gh. The old file's tests: tests/test_locksleft.py.
use crate::common;

use common::ghworld::answer;
use common::PRW;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

fn world(s: &Sandbox, dismissal: Value) {
    s.world(
        &json!({"answers": [
            dismissal,
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
        ]})
        .to_string(),
    );
}

fn refusing() -> Value {
    json!({"args": ["api", &format!("{REVIEWS}/9001/dismissals")], "stdout": "",
        "stderr": "HTTP 502 bad gateway", "code": 1})
}

fn working() -> Value {
    answer(
        &["api", &format!("{REVIEWS}/9001/dismissals")],
        &[],
        "{}".into(),
    )
}

fn prw(s: &Sandbox, words: &[&str]) -> Run {
    s.prw_with(&[("PR_WATCH_BACKGROUND", "s1")], "", words)
}

fn open_errors(s: &Sandbox) -> Vec<Value> {
    s.prw(&["errors", "--json"]).json()["errors"]
        .as_array()
        .unwrap()
        .clone()
}

fn dismissals(s: &Sandbox) -> usize {
    s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("9001/dismissals"))
        .count()
}

#[test]
fn a_lock_left_on_is_tried_again_at_each_check_and_is_one_error_until_it_is_off() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, working());
    let started = prw(&s, &["review", "start-pass", "orders", "301"]);
    assert_eq!(started.code, 0, "{}", started.err);

    // the pass ends while GitHub refuses the dismissal: the pass did not end, the lock stays
    world(&s, refusing());
    let note = s.home().join("note.md");
    std::fs::write(&note, "Nothing outstanding.").unwrap();
    let end = prw(
        &s,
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
    assert_eq!(end.code, 1, "{} {}", end.out, end.err);
    assert!(
        open_errors(&s).is_empty(),
        "nothing in Errors before the one more try"
    );

    // the next check tries once more, GitHub still refuses: one error, naming the PR, with the link
    prw(&s, &["review", "tidy"]);
    let errors = open_errors(&s);
    assert_eq!(errors.len(), 1, "{errors:?}");
    let message = errors[0]["message"].as_str().unwrap();
    assert!(
        message.contains("orders PR 301")
            && message.contains("reviewing lock still on after one more try"),
        "{message}"
    );
    assert_eq!(errors[0]["severity"], "critical");
    assert_eq!(errors[0]["repo"], "orders");
    assert_eq!(errors[0]["pr"], 301);

    // and again: still the one error
    prw(&s, &["review", "tidy"]);
    assert_eq!(open_errors(&s).len(), 1);

    // GitHub is back: the lock comes off and the error works again
    world(&s, working());
    let before = dismissals(&s);
    prw(&s, &["review", "tidy"]);
    assert_eq!(dismissals(&s), before + 1);
    assert!(open_errors(&s).is_empty(), "{:?}", open_errors(&s));
    prw(&s, &["review", "tidy"]);
    assert_eq!(dismissals(&s), before + 1, "nothing left to try");
}
