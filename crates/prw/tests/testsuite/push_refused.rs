//! A push GitHub refuses stops at once and the PR is your call with git's text; a push that fails on the network is
//! tried again at the next check. `prw` as a program with real git on a temp remote whose hook refuses, and the fake gh.
use crate::common;

use crate::pr_fix::{github, prw, CONFIG, T0, T10};
use common::gitworld::{git, kept, remote, stage};
use common::World;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

const REFUSAL: &str = "refusing to allow an OAuth App to create or update workflow `.github/workflows/ci.yml` without `workflow` scope";

fn refuse_pushes(remote: &std::path::Path) {
    let hook = remote.join("hooks").join("pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        format!("#!/bin/sh\necho 'remote: error: {REFUSAL}' >&2\nexit 1\n"),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn staged_rows(w: &World) -> i64 {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT COUNT(*) FROM staged WHERE key = 'orders#167'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

fn replies_posted(w: &World) -> usize {
    w.s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("addPullRequestReviewThreadReply"))
        .count()
}

fn write_reply(w: &World) {
    let said = w.s.prw(&["reply", "orders", "167", "t-1", "Fixed."]);
    assert_eq!(said.code, 0, "{}", said.err);
}

#[test]
fn a_push_github_refuses_stops_at_once_keeps_the_staged_row_and_is_your_call_with_the_whole_line() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    refuse_pushes(&remote.dir);
    write_reply(&w);
    stage(&w.s, "fix.txt", "the fix\n");

    let run = prw(&w, T10, &["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "push_refused");
    assert_eq!(replies_posted(&w), 0, "no reply of a fix that is not up");

    let pr = kept(&w.s, "orders#167");
    assert_eq!(pr["state"], "your_call");
    let why = pr["why"].as_str().unwrap();
    assert!(
        why.contains("[remote rejected]") && why.contains(REFUSAL),
        "{why}"
    );
    assert!(!why.contains('\n'), "{why}");
    assert_eq!(staged_rows(&w), 1, "the staged row stays");
    assert_eq!(remote.branch_head(&w.s), remote.head, "nothing went up");

    // no later check tries again
    assert_eq!(prw(&w, T10, &["check", "--once"]).code, 0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
}

#[test]
fn a_push_that_fails_on_the_network_stays_pushing_and_goes_up_at_the_next_check() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
    write_reply(&w);
    let folder = stage(&w.s, "fix.txt", "the fix\n");
    git(
        &w.s,
        &folder,
        &[
            "config",
            "remote.origin.pushurl",
            "http://127.0.0.1:1/acme/orders.git",
        ],
    );
    git(
        &w.s,
        &folder,
        &[
            "config",
            "remote.origin.url",
            "http://127.0.0.1:1/acme/orders.git",
        ],
    );

    let run = prw(&w, T10, &["fixes-staged", "orders", "167", "--json"]);
    assert_ne!(run.code, 0, "the push failed");
    assert_eq!(replies_posted(&w), 0, "no reply of a fix that is not up");
    assert_eq!(kept(&w.s, "orders#167")["state"], "pushing");

    git(
        &w.s,
        &folder,
        &["config", "remote.origin.url", remote.dir.to_str().unwrap()],
    );
    git(
        &w.s,
        &folder,
        &["config", "--unset", "remote.origin.pushurl"],
    );
    assert_eq!(prw(&w, T10, &["check", "--once"]).code, 0);
    assert_ne!(
        remote.branch_head(&w.s),
        remote.head,
        "the next check pushed"
    );
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
}
