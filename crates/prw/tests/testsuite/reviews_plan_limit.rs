//! The Claude plan's limit, end to end: `prw` run as a program with the fake gh and the fake claude. A pass that met it
//! says so once in Errors, holds every start (also Review now) until the reset and goes on after it.
use crate::common;

use common::reviewsworld::{check, github, prw, CONFIG, T1, T1_5};
use common::{wait, World};

const LIMIT: &str = "You've hit your session limit · resets 9pm (Europe/Chisinau)";
const AFTER_RESET: &str = "2026-11-02T21:30:00Z";

/// The Errors lines of the plan's limit, as `prw errors --all --json` lists them.
fn lines(w: &World) -> Vec<serde_json::Value> {
    w.s.prw(&["errors", "--all", "--json"]).json()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["source"] == "plan-limit")
        .cloned()
        .collect()
}

#[test]
fn the_plan_limit_is_said_once_per_reset_holds_review_now_and_lets_go_at_the_reset() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    w.s.prw(&["send", "orders-201-review", LIMIT]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    check(&w, T1_5);
    assert!(wait(|| w.state_of("orders-201-review") == "ended"));

    // the next check reads the same answer nowhere: one line, not two
    check(&w, T1_5);
    let said = lines(&w);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0]["recoveredAt"].is_null(), "{said:?}");

    // Review now waits for the reset too
    let asked = prw(&w, T1_5, &["review-now", "orders", "201"]);
    assert_eq!(asked.code, 0, "{}", asked.err);
    assert!(asked.out.contains("held by plan"), "{}", asked.out);

    // at the reset the hold goes and the line is marked recovered
    check(&w, AFTER_RESET);
    assert!(!lines(&w)[0]["recoveredAt"].is_null(), "{:?}", lines(&w));
}

#[test]
fn the_fable_limit_holds_no_start_and_leaves_the_plan_alone() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    w.s.prw(&[
        "send",
        "orders-201-review",
        "You've reached your Fable limit",
    ]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    check(&w, T1_5);
    assert!(wait(|| w.state_of("orders-201-review") == "ended"));

    // no plan line in Errors, and Review now is not held by the plan
    check(&w, T1_5);
    assert!(lines(&w).is_empty(), "{:?}", lines(&w));
    let asked = prw(&w, T1_5, &["review-now", "orders", "201"]);
    assert!(!asked.out.contains("held by plan"), "{}", asked.out);
}
