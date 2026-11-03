//! The guards the old app put round a merge, run against `prw` with the fake gh logging every call: a PR into another
//! branch than main, a second PR in the repo at the same check, a check outside the working hours, and gh logged in as
//! someone else. Parity check of 2026-11-03 (dev/specs/rust-parity.md). A guard Rust lacks is an ignored test that
//! names the item which builds it.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::BRANCH;
use serde_json::{json, Value};
use testkit::Sandbox;

use super::act_merge::{merges, review, start, ON};

const MERGED: &str = "pr merge 16";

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
    node["reviews"] = json!({"nodes": [
        review("me", "COMMENTED"),
        {"author": {"login": "ann"}, "state": "APPROVED", "commit": {"oid": format!("h{number}")}}]});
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
#[ignore = "gap, item rust-parity-merge-guards: Rust merges a PR into a branch other than main"]
fn a_pr_into_another_branch_than_main_is_never_merged() {
    let s = start(ON);
    world(&s, &[approved(167, "release/1.0")], vec![]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
}

#[test]
#[ignore = "gap, item rust-parity-merge-guards: Rust merges every ready PR of a repo in one check"]
fn one_merge_per_repo_at_a_check_the_others_wait_for_the_next() {
    let s = start(ON);
    world(&s, &[approved(167, "main"), approved(168, "main")], vec![]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 1, "{:?}", merges(&s));
}

#[test]
#[ignore = "gap, item rust-parity-merge-guards: Rust merges outside the working hours"]
fn nothing_is_merged_outside_the_working_hours() {
    let s = start(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_merge": {"on": true},
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#,
    );
    world(&s, &[approved(167, "main")], vec![]);
    let run = s.prw_with(
        &[
            ("PRW_NOW", "2026-11-02T22:00:00Z"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        &["check", "--once"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
}

#[test]
#[ignore = "gap, item rust-parity-merge-guards: Rust writes to GitHub as whoever gh is logged in as"]
fn nothing_is_merged_while_gh_is_logged_in_as_someone_else() {
    let s = start(ON);
    let other = answer(&["api", "user"], &[], "mallory\n".into());
    world(&s, &[approved(167, "main")], vec![other]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
}
