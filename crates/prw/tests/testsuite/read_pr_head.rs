//! `prw read pr` for a review: a file that exists only on the PR's head is read at that head (PR Watch fetches it), and
//! a diff longer than a page says where it was cut and how to read the rest.
use crate::common;

use common::chatworld::{jira_with_create, story};
use common::ghworld::answer;
use common::gitworld::git;
use common::ticketworld::world_of;
use serde_json::json;

const PAGE: usize = 400;

#[test]
fn a_file_only_on_the_pr_head_is_read_there_and_a_long_diff_is_paged_with_its_next_word() {
    let jira = jira_with_create(&[story("API-5121", "Add the void flag to orders")]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let remote = common::gitworld::remote(&w.s);
    // GitHub keeps every PR's head at refs/pull/<n>/head, merged or not; b.txt is on the PR only
    git(
        &w.s,
        &remote.teammate,
        &["push", "-q", "origin", "HEAD:refs/pull/190/head"],
    );
    let diff: String = (1..=728).map(|n| format!("+line {n}\n")).collect();
    w.s.world(
        &json!({"answers": [
            answer(&["pr", "diff", "190"], &[], diff),
            answer(&["pr", "view", "190"], &[], json!({"title": "t", "state": "OPEN", "author": {"login": "ann"},
                "headRefName": "feature/x", "baseRefName": "main", "body": "", "files": [],
                "comments": [], "reviews": [], "statusCheckRollup": []}).to_string()),
            answer(&["api", "repos/acme/orders/pulls/190/comments"], &[], "[]".into()),
        ]})
        .to_string(),
    );

    // main has no b.txt; the PR's head has it
    let on_main = w.s.prw(&["read", "code", "orders", "show", "b.txt"]);
    assert_ne!(on_main.code, 0, "{}", on_main.out);
    let file = w.s.prw(&["read", "pr", "orders", "190", "file", "b.txt"]);
    assert_eq!(file.code, 0, "{}", file.err);
    assert_eq!(file.out, "the thing\n");
    assert_eq!(
        w.s.prw(&["read", "pr", "orders", "190", "file", "../x"])
            .code,
        2
    );
    assert_eq!(
        w.s.prw(&["read", "pr", "orders", "190", "file", "nothing.txt"])
            .code,
        2
    );

    // the PR read says how much was cut and the word for the rest
    let pr = w.s.prw(&["read", "pr", "orders", "190"]);
    assert_eq!(pr.code, 0, "{}", pr.err);
    assert!(
        pr.out.contains(&format!(
            "cut at {PAGE} of 728 lines; read the rest with `prw read pr orders 190 diff {}`",
            PAGE + 1
        )),
        "{}",
        pr.out
    );
    // the next page goes on from line 401 to the end and says it is the end
    let second = w.s.prw(&["read", "pr", "orders", "190", "diff", "401"]);
    assert_eq!(second.code, 0, "{}", second.err);
    assert!(second.out.starts_with("+line 401\n"), "{}", second.out);
    assert!(second.out.contains("+line 728\n"), "{}", second.out);
    assert!(
        second.out.contains("end of the diff (728 lines)"),
        "{}",
        second.out
    );
    // a start past the end or not a number is refused
    assert_eq!(
        w.s.prw(&["read", "pr", "orders", "190", "diff", "801"])
            .code,
        2
    );
    assert_eq!(
        w.s.prw(&["read", "pr", "orders", "190", "diff", "x"]).code,
        2
    );
}

#[test]
fn a_recheck_reads_only_what_changed_between_the_last_reviewed_head_and_the_new_one() {
    let jira = jira_with_create(&[story("API-5121", "Add the void flag to orders")]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let remote = common::gitworld::remote(&w.s);
    let old = git(&w.s, &remote.teammate, &["rev-parse", "HEAD"]);
    std::fs::write(
        remote.teammate.join("later.txt"),
        "pushed after the review\n",
    )
    .unwrap();
    git(&w.s, &remote.teammate, &["add", "later.txt"]);
    git(&w.s, &remote.teammate, &["commit", "-q", "-m", "later"]);
    let new = git(&w.s, &remote.teammate, &["rev-parse", "HEAD"]);
    git(
        &w.s,
        &remote.teammate,
        &["push", "-q", "origin", "HEAD:refs/pull/190/head"],
    );

    let range =
        w.s.prw(&["read", "pr", "orders", "190", "range", &old, &new]);
    assert_eq!(range.code, 0, "{}", range.err);
    assert!(
        range.out.contains("+pushed after the review"),
        "{}",
        range.out
    );
    assert!(
        !range.out.contains("the thing"),
        "only the new commit: {}",
        range.out
    );
    let bad =
        w.s.prw(&["read", "pr", "orders", "190", "range", "--output=x", &new]);
    assert_eq!(bad.code, 2, "{}", bad.out);
}
