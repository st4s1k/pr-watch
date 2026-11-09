//! Asking reviewers, end to end with the fake gh: a PR you opened yourself asks nobody, the switches and the working
//! hours hold the asking back, and a push that only rebased asks nobody again.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with, ticket_session};
use common::gitworld::{kept, remote, BRANCH};
use serde_json::json;
use testkit::Sandbox;

use crate::pr_merge::{asked, check, post, review, search};

fn config(extra: &str) -> String {
    format!(
        r#"{{"me": "me", "repos": [{{"repo": "acme/orders", "name": "orders"}}], "auto_merge": {{"on": true}}{extra}}}"#
    )
}

/// PR 167 of yours (ORD-5), clean, at `head`, with ann's approval given at `reviewed`.
fn github(s: &Sandbox, (head, reviewed): (&str, &str)) {
    let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
    node["reviews"] = json!({"nodes": [review("ann", "APPROVED", reviewed)]});
    open_prs_with(s, &[(number, node)], vec![search(), post()]);
}

fn check_at(s: &Sandbox, now: &str) {
    let run = s.prw_with(
        &[("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")],
        "",
        &["check", "--once"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn a_pr_you_opened_yourself_asks_nobody_and_a_ticket_sessions_pr_asks_one() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(""));
    let (number, node) = mine(167, ("h167", BRANCH, "main"), "clean");
    open_prs_with(&s, &[(number, node)], vec![search(), post()]);
    check(&s);
    assert!(asked(&s).is_empty(), "{:?}", asked(&s));
    // PR Watch's session worked on ORD-5: its PR is asked, once
    ticket_session(&s, "ORD-5");
    check(&s);
    assert_eq!(asked(&s).len(), 1, "{:?}", asked(&s));
    check(&s);
    assert_eq!(asked(&s).len(), 1, "once per PR");
}

#[test]
fn with_ask_for_reviewers_off_a_ticket_sessions_pr_asks_nobody() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(r#", "tickets": {"ask_reviewers": false}"#));
    ticket_session(&s, "ORD-5");
    let (number, node) = mine(167, ("h167", BRANCH, "main"), "clean");
    open_prs_with(&s, &[(number, node)], vec![search(), post()]);
    check(&s);
    assert!(asked(&s).is_empty(), "{:?}", asked(&s));
}

#[test]
fn ask_again_is_held_back_by_its_switch_and_by_the_working_hours() {
    let hours = r#", "working_hours": {"on": true, "from": "08:00", "to": "19:00"}"#;
    for (extra, now, asks) in [
        (hours, "2026-11-02T22:00:00Z", false),
        (
            r#", "ask_again": {"on": false}"#,
            "2026-11-02T10:00:00Z",
            false,
        ),
        (hours, "2026-11-02T10:00:00Z", true),
    ] {
        let s = Sandbox::new(common::PRW);
        s.config(&config(extra));
        github(&s, ("h2", "h1"));
        check_at(&s, now);
        assert_eq!(
            !asked(&s).is_empty(),
            asks,
            "{extra} at {now}: {:?}",
            asked(&s)
        );
    }
}

#[test]
fn a_push_that_only_rebased_asks_nobody_again() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(r#", "auto_rebase": {"on": true}"#));
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "behind");
    node["reviews"] = json!({"nodes": [review("ann", "APPROVED", &remote.head)]});
    open_prs_with(
        &s,
        &[(number, node)],
        vec![
            search(),
            post(),
            answer(
                &["api", "-X", "POST"],
                &["issues/167/comments"],
                "{}".into(),
            ),
        ],
    );
    check(&s);
    let rebased = remote.branch_head(&s);
    assert_ne!(rebased, remote.head, "PR Watch rebased the branch");
    // GitHub shows the new head, ann's approval is of the old one: the rebase changed no patch, it still stands
    github(&s, (&rebased, &remote.head));
    check(&s);
    assert!(asked(&s).is_empty(), "{:?}", asked(&s));
    assert_ne!(kept(&s, "orders#167")["state"], "behind_main");
}

#[test]
fn right_after_its_own_rebase_a_reviewer_with_an_open_comment_is_asked_again_as_the_old_app_did() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(r#", "auto_rebase": {"on": true}"#));
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "behind");
    node["reviews"] = json!({"nodes": [review("ann", "APPROVED", "old")]});
    node["reviewThreads"] = json!({"nodes": [{"id": "t-ann", "isResolved": false,
        "comments": {"nodes": [{"author": {"login": "ann", "name": "Ann"}}]}}]});
    let note = answer(
        &["api", "-X", "POST"],
        &["issues/167/comments"],
        "{}".into(),
    );
    open_prs_with(&s, &[(number, node)], vec![search(), post(), note]);
    check(&s);
    assert_ne!(
        remote.branch_head(&s),
        remote.head,
        "PR Watch rebased the branch"
    );
    let sent = asked(&s);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("reviewers[]=ann"), "{sent:?}");
}

/// PR 167 of ticket ORD-5, ann already asked or not, then one check.
fn group_check(s: &Sandbox, already: bool) {
    ticket_session(s, "ORD-5");
    let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
    if already {
        node["reviewRequests"] = json!({"nodes": [{"requestedReviewer": {"login": "ann"}}]});
    }
    open_prs_with(s, &[(number, node)], vec![search(), post()]);
    check(s);
}

fn who(s: &Sandbox) -> Vec<String> {
    let mut who: Vec<String> = asked(s)
        .iter()
        .filter_map(|call| call.rsplit("reviewers[]=").next().map(String::from))
        .collect();
    who.sort();
    who
}

#[test]
fn a_repos_group_is_asked_whole_and_you_are_left_out() {
    let s = Sandbox::new(common::PRW);
    s.config(&group_config(r#""reviewer_group": "team""#, ""));
    group_check(&s, false);
    assert_eq!(who(&s), ["ann", "bob", "dee", "eve"], "{:?}", asked(&s));
    check(&s);
    assert_eq!(asked(&s).len(), 4, "once per PR");
}

#[test]
fn a_pr_with_someone_already_asked_asks_no_one_from_the_group() {
    let s = Sandbox::new(common::PRW);
    s.config(&group_config(r#""reviewer_group": "team""#, ""));
    group_check(&s, true);
    assert!(asked(&s).is_empty(), "{:?}", asked(&s));
}

fn group_config(repo_extra: &str, top: &str) -> String {
    format!(
        r#"{{"me": "me", "repos": [{{"repo": "acme/orders", "name": "orders", {repo_extra}}}], "auto_merge": {{"on": true}}, "groups": {{"team": ["ann", "bob", "me", "dee", "eve"]}}{top}}}"#
    )
}

#[test]
fn a_repo_with_no_group_of_its_own_asks_the_default_group() {
    let s = Sandbox::new(common::PRW);
    s.config(&group_config(
        r#""folder": """#,
        r#", "default_reviewer_group": "team""#,
    ));
    group_check(&s, false);
    assert_eq!(who(&s), ["ann", "bob", "dee", "eve"], "{:?}", asked(&s));
}

#[test]
fn with_no_group_at_all_one_reviewer_is_asked_in_turn() {
    let s = Sandbox::new(common::PRW);
    s.config(&group_config(r#""folder": """#, ""));
    group_check(&s, false);
    assert_eq!(who(&s).len(), 1, "{:?}", asked(&s));
}
