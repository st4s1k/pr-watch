//! The act of a merge, on its own: `prw` run as a program with the fake gh logging every call. With a required check
//! red or a review asking for changes, the fake gh sees no merge call and the card says why; with Auto-merge off it
//! sees none; approved and green it sees one, with the head read; a merge GitHub refuses shows GitHub's why and the PR
//! is not marked Merged.
use crate::common;

use common::ghworld::{answer, main_checks, mine, open_prs_with};
use common::gitworld::{kept, BRANCH};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

pub(crate) const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;
pub(crate) const OFF: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

pub(crate) fn review(by: &str, state: &str) -> Value {
    json!({"author": {"login": by}, "state": state, "commit": {"oid": "h167"}})
}

/// Your PR 167, reviewed by you and approved by ann, as `change` leaves it; `merge` is what the fake gh says of the
/// merge call: its stderr and exit code.
pub(crate) fn github(s: &Sandbox, change: fn(&mut Value), merge: (&str, u64)) {
    let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
    node["reviews"] = json!({"nodes": [review("me", "COMMENTED"), review("ann", "APPROVED")]});
    change(&mut node);
    let mut said = answer(&["pr", "merge"], &[], String::new());
    said["stderr"] = json!(merge.0);
    said["code"] = json!(merge.1);
    // main's own checks are green
    let main = main_checks("success");
    open_prs_with(s, &[(number, node)], vec![said, main]);
}

pub(crate) fn quiet(_: &mut Value) {}

pub(crate) fn check(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

pub(crate) fn merges(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("pr merge"))
        .collect()
}

pub(crate) fn state(s: &Sandbox) -> String {
    kept(s, "orders#167")["state"].as_str().unwrap().to_string()
}

pub(crate) fn line(s: &Sandbox) -> Value {
    s.prw(&["cards", "--json"]).json()["cards"][0]["merge"].clone()
}

pub(crate) fn start(config: &str) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(config);
    s
}

#[test]
fn a_red_required_check_or_a_change_request_is_never_merged() {
    let s = start(ON);
    github(
        &s,
        |node| {
            node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
                {"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true}]}}}}]});
        },
        ("", 0),
    );
    check(&s);
    check(&s);
    assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
    assert_eq!(line(&s)["text"], "waits: a check failed");

    let s = start(ON);
    github(
        &s,
        |node| {
            node["reviews"]["nodes"].as_array_mut().unwrap().push(json!({"author": {"login": "bob"}, "state": "CHANGES_REQUESTED", "commit": {"oid": "h167"}}))
        },
        ("", 0),
    );
    check(&s);
    check(&s);
    assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
    assert_eq!(line(&s)["text"], "waits: changes requested");
    assert_ne!(state(&s), "merged");
}

#[test]
fn auto_merge_off_merges_nothing_and_the_card_switch_holds_one_pr() {
    let s = start(OFF);
    github(&s, quiet, ("", 0));
    check(&s);
    check(&s);
    assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
    assert_eq!(state(&s), "waits_for_github");
    assert!(line(&s).is_null(), "no merge line while Merge is off");

    // on globally, but this card's switch is off
    let s = start(ON);
    github(&s, quiet, ("", 0));
    assert_eq!(
        s.prw(&["switch", "orders#167", "auto_merge", "off"]).code,
        0
    );
    check(&s);
    assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
}

#[test]
fn approved_and_green_is_merged_once_with_the_head_it_read() {
    let s = start(ON);
    github(&s, quiet, ("", 0));
    check(&s);
    let done = merges(&s);
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(
        done[0].contains("pr merge 167 -R acme/orders --squash --match-head-commit h167"),
        "{done:?}"
    );
    assert_eq!(state(&s), "merged");
    check(&s);
    assert_eq!(merges(&s).len(), 1, "a merged PR is not merged again");
}

#[test]
fn a_merge_github_refuses_shows_its_why_and_is_not_marked_merged() {
    let s = start(ON);
    github(
        &s,
        quiet,
        (
            "Pull request is not mergeable: the base branch policy prohibits the merge.",
            1,
        ),
    );
    check(&s);
    assert_eq!(merges(&s).len(), 1);
    assert_eq!(state(&s), "merge_refused");
    let said = line(&s);
    assert_eq!(said["kind"], "refused");
    assert!(
        said["text"]
            .as_str()
            .unwrap()
            .contains("the base branch policy prohibits the merge"),
        "{said}"
    );
    check(&s);
    assert_eq!(
        merges(&s).len(),
        1,
        "a refused PR waits for you, it is not tried again"
    );
    assert_eq!(state(&s), "merge_refused");
}

#[test]
fn a_merge_stopped_with_its_check_is_no_refusal_and_waits_for_the_next_check() {
    let s = start(ON);
    github(
        &s,
        quiet,
        ("gh was stopped: its check ran past its limit", 1),
    );
    check(&s);
    assert_eq!(merges(&s).len(), 1);
    assert_eq!(
        state(&s),
        "merging",
        "it may have landed: the next check reads it, it is not kept as refused"
    );
    check(&s);
    assert_eq!(merges(&s).len(), 2, "the next check tries it again");
}
