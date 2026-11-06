//! A teammate's PR that no rule reviews waits quietly, end to end: `prw` run as a program with the fake gh. With Auto
//! review off, no pass is queued, so the PR stays in Waits for GitHub (never In review, never parked).
use crate::common;

use common::reviewsworld::{check, github, CONFIG, T1};
use common::World;

#[test]
fn a_teammates_pr_with_auto_review_off_waits_for_github_not_in_review() {
    let w = World::new(&CONFIG.replace(
        "\"auto_review\": {\"on\": true",
        "\"auto_review\": {\"on\": false",
    ));
    github(&w);
    check(&w, T1);
    check(&w, T1);

    let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
    let rows = list["states"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["key"] == "orders#201"), "{list}");
    for row in rows {
        assert_eq!(row["state"], "waits_for_github", "{row}");
        assert_eq!(row["parked"], false, "{row}");
    }
}
