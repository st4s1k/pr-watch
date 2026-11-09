//! A head whose pass already ended counts as reviewed, end to end: `prw` run as a program with the fake gh. A pass
//! that posted nothing leaves another's PR in Waits for GitHub over every later check; a new head is read again.
use crate::common;

use common::ghworld::{node, open_prs};
use common::reviewsworld::{check, github, T1};
use common::World;
use serde_json::{json, Value};

const SESSION: &str = "orders-201-review";

fn pr_row(w: &World) -> Value {
    let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
    let row = list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == "orders#201")
        .cloned();
    row.expect("orders#201 kept")
}

fn as_session(w: &World, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = T1.into();
    w.run(
        &[
            ("PR_WATCH_BACKGROUND", SESSION),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        words,
    )
}

#[test]
fn a_head_whose_pass_ended_with_nothing_posted_stays_waits_for_github() {
    let w = World::new(common::reviewsworld::CONFIG);
    github(&w);
    check(&w, T1);
    assert_eq!(pr_row(&w)["state"], "in_review");
    let start = as_session(&w, &["review", "start-pass", "orders", "201"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let end = as_session(
        &w,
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
    assert_eq!(end.code, 0, "{}", end.err);
    let ended = pr_row(&w);
    assert_eq!(ended["state"], "waits_for_github", "{ended}");

    check(&w, T1);
    check(&w, T1);
    let after = pr_row(&w);
    assert_eq!(after["state"], "waits_for_github", "{after}");
    assert_eq!(
        after["version"], ended["version"],
        "no state change: {after}"
    );

    // a new head is read again
    open_prs(
        &w.s,
        &[(
            201,
            node(201, "ann", "Fix a thing", json!({"headRefOid": "hnew"})),
        )],
    );
    check(&w, T1);
    assert_eq!(pr_row(&w)["state"], "in_review");
}

#[test]
fn a_pass_cannot_end_marking_a_head_it_did_not_read() {
    let w = World::new(common::reviewsworld::CONFIG);
    github(&w);
    check(&w, T1);
    let start = as_session(&w, &["review", "start-pass", "orders", "201"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let end = as_session(
        &w,
        &[
            "review",
            "end-pass",
            "orders",
            "201",
            "--head",
            "hpushed",
            "--verdict",
            "comment",
        ],
    );
    assert_ne!(end.code, 0, "{}", end.out);
    assert!(end.err.contains("read h201, not hpushed"), "{}", end.err);
    // the head it read still ends the pass
    let end = as_session(
        &w,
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
    assert_eq!(end.code, 0, "{}", end.err);
}
