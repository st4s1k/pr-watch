//! The act of a reply to a teammate's comment, on its own: the thread is read again right before the post, and nothing
//! goes when a reply of yours is there or a newer comment is; a reply in the conversation names its comment. `prw` runs
//! as a program with real git and the fake gh logging every call.
use crate::common;

use common::ghworld::answer;
use common::gitworld::{picture, remote, send, stage};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const OLD: &str = "2020-01-01T00:00:00Z";
const NEWER: &str = "2099-01-01T00:00:00Z";
const ISSUE: &str = "repos/acme/orders/issues/167/comments";

fn said(by: &str, at: &str, body: &str) -> Value {
    let id = if by == "lena" { "IC_1" } else { "IC_9" };
    json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#issuecomment-{id}"),
        "createdAt": at, "body": body, "author": {"login": by, "__typename": "User"}})
}

/// GitHub's world: the thread read again gives these comments, the conversation gives these.
fn world(s: &Sandbox, line: Vec<Value>, conversation: Vec<Value>) {
    s.world(
        &json!({"answers": [
            answer(&["api", "graphql"], &["node(id: $thread)"], json!({"data": {"node": {
                "__typename": "PullRequestReviewThread", "isResolved": false,
                "comments": {"nodes": line}}}}).to_string()),
            answer(&["api", "graphql"], &["again:"], json!({"data": {"repository": {"again": {
                "comments": {"nodes": conversation}, "reviews": {"nodes": []}}}}}).to_string()),
            answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
            answer(&["api", ISSUE], &[], "{}".into()),
        ]})
        .to_string(),
    );
}

fn conversation_thread() -> Value {
    json!({"id": "IC_1", "by": "lena", "name": "Lena", "path": "", "line": 0, "kind": "conversation",
        "body": "Rename the flag.", "url": "https://github.com/acme/orders/pull/167#issuecomment-IC_1", "at": OLD})
}

fn calls(s: &Sandbox, word: &str) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains(word))
        .collect()
}

/// A reply to `thread` kept, a push of a staged fix to carry it.
fn pushed(s: &Sandbox, thread: &str, extra: Value) {
    s.config(CONFIG);
    let remote = remote(s);
    send(s, vec![picture(&remote.head, extra)]);
    let run = s.prw(&["reply", "orders", "167", thread, "Renamed it."]);
    assert_eq!(run.code, 0, "{}", run.err);
    stage(s, "fix.txt", "the fix\n");
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "pushed");
}

#[test]
fn nothing_goes_to_a_line_thread_that_has_a_newer_teammate_comment() {
    let s = Sandbox::new(PRW);
    world(
        &s,
        vec![
            said("ann", OLD, "why?"),
            said("ann", NEWER, "and also this?"),
        ],
        vec![],
    );
    pushed(&s, "t-1", json!({}));
    assert!(
        calls(&s, "node(id: $thread)").len() == 1,
        "the thread is read again first"
    );
    assert!(
        calls(&s, "addPullRequestReviewThreadReply").is_empty(),
        "{:?}",
        s.gh_calls()
    );
}

#[test]
fn nothing_goes_to_a_line_thread_where_a_reply_of_yours_is_there_already() {
    let s = Sandbox::new(PRW);
    world(
        &s,
        vec![said("ann", OLD, "why?"), said("me", NEWER, "Because.")],
        vec![],
    );
    pushed(&s, "t-1", json!({}));
    assert!(
        calls(&s, "addPullRequestReviewThreadReply").is_empty(),
        "{:?}",
        s.gh_calls()
    );
}

#[test]
fn a_line_thread_with_nothing_new_gets_its_reply_once() {
    let s = Sandbox::new(PRW);
    world(&s, vec![said("ann", OLD, "why?")], vec![]);
    pushed(&s, "t-1", json!({}));
    assert_eq!(calls(&s, "addPullRequestReviewThreadReply").len(), 1);
}

#[test]
fn a_reply_in_the_conversation_names_its_comment_and_goes_once() {
    let s = Sandbox::new(PRW);
    world(&s, vec![], vec![said("lena", OLD, "Rename the flag.")]);
    pushed(
        &s,
        "IC_1",
        json!({"threads": [conversation_thread()], "teammate_comments": 1}),
    );
    let posted = calls(&s, ISSUE);
    assert_eq!(posted.len(), 1, "{:?}", s.gh_calls());
    assert!(
        posted[0].contains(
            "> [lena](https://github.com/acme/orders/pull/167#issuecomment-IC_1): Rename the flag."
        ),
        "{}",
        posted[0]
    );
    assert!(posted[0].contains("Renamed it."), "{}", posted[0]);
    assert!(
        calls(&s, "addPullRequestReviewThreadReply").is_empty(),
        "not a thread reply"
    );
}

#[test]
fn nothing_goes_to_a_conversation_comment_with_a_newer_comment_or_a_reply_already() {
    for there in [
        said("kim", NEWER, "I disagree."),
        said("me", NEWER, "> Rename the flag.\n\nSure."),
    ] {
        let s = Sandbox::new(PRW);
        world(
            &s,
            vec![],
            vec![said("lena", OLD, "Rename the flag."), there],
        );
        pushed(
            &s,
            "IC_1",
            json!({"threads": [conversation_thread()], "teammate_comments": 1}),
        );
        assert!(calls(&s, ISSUE).is_empty(), "{:?}", s.gh_calls());
    }
}
