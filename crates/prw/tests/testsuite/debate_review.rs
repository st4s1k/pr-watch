//! A finding the review has not settled is open work on the card and holds the merge, whatever the fix session said
//! (orders#180 f3, 2026-11-06: Debating, yet the card said "Ready to merge · all clear"). `prw` runs as a program with
//! the fake gh and the fake claude.
use crate::common;

use crate::common::fixworld::{at, item_state, mine_github_with, my_card, thread, told_on, B};
use common::World;
use serde_json::Value;

/// PR 167 with one finding f1 of the private review, only a teammate's comment on GitHub, and the review having read the head.
fn reviewed_with_finding() -> World {
    let w = told_on(|w| mine_github_with(w, vec![thread("t-1", "ann", "why?")]));
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT INTO serve (name, value) VALUES ('note:privreviewed:orders#167', 'h167')",
        [],
    )
    .unwrap();
    w
}

fn ready_points(card: &Value, point: u64) -> Vec<Value> {
    card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["point"] == point)
        .cloned()
        .collect()
}

#[test]
fn a_finding_the_fix_session_answered_is_a_missing_point_of_the_card() {
    let w = reviewed_with_finding();
    assert_eq!(
        at(
            &w,
            B,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "no-change",
                "No change needed"
            ]
        )
        .code,
        0
    );
    assert_eq!(item_state(&w, "f1"), "debating");
    let card = my_card(&w, B);
    let found = ready_points(&card, 1);
    assert_eq!(found.len(), 1, "{card:#}");
    assert_eq!(found[0]["kind"], "findings");
    assert_eq!(found[0]["n"], 1);
    assert_eq!(card["ready"]["line"]["state"], "not", "{card:#}");
    assert_eq!(card["ready"]["ready"], false);
}

#[test]
fn an_open_finding_is_a_missing_point_and_a_finding_for_you_is_the_seventh() {
    let w = reviewed_with_finding();
    let card = my_card(&w, B);
    assert_eq!(ready_points(&card, 1).len(), 1, "open: {card:#}");
    for round in 1..=4 {
        let said = format!("round {round}");
        assert_eq!(
            at(
                &w,
                B,
                &["settled", "orders", "167", "f1", "no-change", &said]
            )
            .code,
            0
        );
    }
    assert_eq!(item_state(&w, "f1"), "your_call");
    let card = my_card(&w, B);
    assert!(ready_points(&card, 1).is_empty(), "{card:#}");
    let call = ready_points(&card, 7);
    assert_eq!(call.len(), 1, "{card:#}");
    assert_eq!(call[0]["kind"], "calls");
}
