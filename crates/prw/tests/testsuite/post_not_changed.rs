//! A "not changed" reply goes up at the check when Post every reply is on and no push is due, so the thread counts as
//! answered and a PR in Fixing with nothing else open leaves it. With the switch off it waits for the card's Post; a
//! thread that has a reply of yours on GitHub gets nothing.
use crate::common;

use crate::fix::pr_fix::{github, prw, CONFIG, T0, T9};
use common::gitworld::{kept, remote, Remote};
use common::World;
use serde_json::{json, Value};

const OFF: &str = r#"{"me": "me", "check_interval": 0, "post_every_reply": {"on": false},
    "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

/// Thread t-1 of ann, answered by `last` when there is one.
fn threads(last: Option<&str>) -> Value {
    let comment = |by: &str, at: &str| {
        json!({"author": {"login": by, "name": by}, "body": "why?", "createdAt": at,
            "url": "https://github.com/acme/orders/pull/167#t-1"})
    };
    let mut nodes = vec![comment("ann", "2026-11-02T09:00:00Z")];
    if let Some(by) = last {
        nodes.push(comment(by, "2026-11-02T10:05:00Z"));
    }
    json!({"reviewThreads": {"nodes": [{"id": "t-1", "isResolved": false, "isOutdated": false,
        "path": "b.txt", "line": 1, "comments": {"nodes": nodes},
        "last": {"nodes": [{"author": {"login": last.unwrap_or("ann")}}]}}]}})
}

fn posts(w: &World) -> usize {
    w.s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("addPullRequestReviewThreadReply"))
        .count()
}

fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

/// A PR in Fixing whose only open thread has a written "not changed" reply, nothing staged.
fn written(config: &str) -> (World, Remote) {
    let w = World::new(config);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, threads(None));
    check(&w, T0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    let said = prw(
        &w,
        T0,
        &[
            "settled",
            "orders",
            "167",
            "t-1",
            "no-change",
            "outside the ticket",
            "--reply",
            "Not in this PR.",
        ],
    );
    assert_eq!(said.code, 0, "{}", said.err);
    assert_eq!(posts(&w), 0, "writing it posts nothing");
    (w, remote)
}

#[test]
fn a_not_changed_reply_goes_up_at_the_check_when_no_push_is_due_and_the_pr_leaves_fixing() {
    let (w, remote) = written(CONFIG);
    check(&w, T9);
    assert_eq!(posts(&w), 1, "{:?}", w.s.gh_calls());
    // GitHub has the reply now: the thread is answered, nothing is open, the PR leaves Fixing
    github(&w, &remote, threads(Some("me")));
    check(&w, T9);
    assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
    check(&w, T9);
    assert_eq!(posts(&w), 1, "once");
}

#[test]
fn with_post_every_reply_off_the_reply_waits_for_the_card() {
    let (w, _) = written(OFF);
    check(&w, T9);
    check(&w, T9);
    assert_eq!(posts(&w), 0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
}

#[test]
fn a_thread_that_has_a_reply_of_yours_on_github_gets_nothing() {
    let (w, remote) = written(CONFIG);
    github(&w, &remote, threads(Some("me")));
    check(&w, T9);
    assert_eq!(posts(&w), 0, "{:?}", w.s.gh_calls());
}

#[test]
fn a_reply_of_a_fix_not_pushed_yet_waits_for_its_push() {
    let (w, _) = written(CONFIG);
    let folder = common::gitworld::stage(&w.s, "fix.txt", "the fix\n");
    let fixed = prw(
        &w,
        T0,
        &[
            "settled",
            "orders",
            "167",
            "t-1",
            "fixed",
            "renamed",
            "--reply",
            "Fixed: renamed it.",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    assert_eq!(fixed.code, 0, "{}", fixed.err);
    check(&w, T9);
    assert_eq!(posts(&w), 0, "{:?}", w.s.gh_calls());
}
