//! The guards the old app put round a merge, run against `prw` with the fake gh logging every call: a PR into another
//! branch than main, a second PR in the repo at the same check, a check outside the working hours, and gh logged in as
//! someone else. Parity check of 2026-11-03 (dev/specs/rust-parity.md).
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::BRANCH;
use serde_json::{json, Value};
use testkit::Sandbox;

use super::act_merge::{line, merges, start, ON};

const MERGED: &str = "pr merge 16";
const HOURS: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_merge": {"on": true},
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#;

/// The merge answer of the fake gh and main's green checks, the answers every merge test needs.
fn merge_answers() -> Vec<Value> {
    let mut said = answer(&["pr", "merge"], &[], String::new());
    said["code"] = json!(0);
    let main = answer(
        &[
            "api",
            "repos/acme/orders/commits/main/check-runs?per_page=100",
        ],
        &[],
        "0\n".into(),
    );
    vec![said, main]
}

/// Your approved, green PR `number` into `base`.
fn approved(number: u32, base: &str) -> (u32, Value) {
    let branch = if number == 167 {
        BRANCH
    } else {
        "feature/y-168"
    };
    let (number, mut node) = mine(number, (&format!("h{number}"), branch, base), "clean");
    let at = |by: &str, state: &str| json!({"author": {"login": by}, "state": state, "commit": {"oid": format!("h{number}")}});
    node["reviews"] = json!({"nodes": [at("me", "COMMENTED"), at("ann", "APPROVED")]});
    (number, node)
}

fn world(s: &Sandbox, prs: &[(u32, Value)], more: Vec<Value>) {
    let mut answers = more;
    answers.extend(merge_answers());
    open_prs_with(s, prs, answers);
}

fn merged(s: &Sandbox) -> usize {
    merges(s)
        .iter()
        .filter(|call| call.contains(MERGED))
        .count()
}

#[test]
fn a_pr_into_another_branch_than_main_is_never_merged() {
    let s = start(ON);
    world(&s, &[approved(167, "release/1.0")], vec![]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
    let said = line(&s);
    assert_eq!(said["kind"], "base", "{said}");
    assert_eq!(said["text"], "not merged: its base is release/1.0");
}

#[test]
fn one_merge_per_repo_at_a_check_the_others_wait_for_the_next() {
    let s = start(ON);
    world(&s, &[approved(167, "main"), approved(168, "main")], vec![]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 1, "{:?}", merges(&s));
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        merged(&s),
        2,
        "the next check merges the other: {:?}",
        merges(&s)
    );
}

#[test]
fn a_repo_that_could_not_be_read_at_this_check_merges_nothing() {
    let s = start(ON);
    world(&s, &[approved(167, "main"), approved(168, "main")], vec![]);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(merged(&s), 1, "{:?}", merges(&s));
    // GitHub answers the merge but not the read of the repo: the PR left in Merging waits
    s.world(&json!({ "answers": merge_answers() }).to_string());
    s.prw(&["check", "--once"]);
    assert_eq!(merged(&s), 1, "{:?}", merges(&s));
}

/// `check --once` of a world with one approved PR into main, with the clock at `now`.
fn check_at(now: &str) -> (Sandbox, usize) {
    let s = start(HOURS);
    world(&s, &[approved(167, "main")], vec![]);
    let run = s.prw_with(
        &[("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")],
        "",
        &["check", "--once"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let count = merged(&s);
    (s, count)
}

#[test]
fn nothing_is_merged_outside_the_working_hours() {
    let (s, count) = check_at("2026-11-02T22:00:00Z");
    assert_eq!(count, 0, "{:?}", s.gh_calls());
}

#[test]
fn inside_the_working_hours_it_is_merged() {
    let (s, count) = check_at("2026-11-02T10:00:00Z");
    assert_eq!(count, 1, "{:?}", s.gh_calls());
}

#[test]
fn nothing_is_merged_while_gh_is_logged_in_as_someone_else() {
    let s = start(ON);
    let other = answer(&["api", "user"], &[], "mallory\n".into());
    world(&s, &[approved(167, "main")], vec![other]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
    let errors = s.prw(&["errors", "--json"]).json()["errors"].to_string();
    assert!(
        errors.contains("mallory"),
        "Errors says who gh is: {errors}"
    );
}
