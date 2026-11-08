//! A review that ended moves its PR on, end to end: `prw` run as a program with the fake gh and the fake claude. A pass
//! for a teammate's PR ends done with its comments posted: the PR leaves In review (its review job is over) and is
//! not parked there.
use crate::common;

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
fn a_pass_that_ended_done_moves_its_pr_out_of_in_review() {
    let w = World::new(common::reviewsworld::CONFIG);
    github(&w);
    check(&w, T1);
    assert_eq!(pr_row(&w)["state"], "in_review");

    let file = w.s.home().join("findings.json");
    let review =
        json!({"body": "", "comments": [{"path": "src/a.rs", "line": 4, "body": "Rename this."}]});
    std::fs::write(&file, review.to_string()).unwrap();
    let start = as_session(&w, &["review", "start-pass", "orders", "201"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let post = as_session(
        &w,
        &["review", "post", "orders", "201", file.to_str().unwrap()],
    );
    assert_eq!(post.code, 0, "{}", post.err);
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

    let row = pr_row(&w);
    assert_eq!(row["state"], "waits_for_github", "{row}");
    assert_eq!(row["parked"], false, "{row}");
}
