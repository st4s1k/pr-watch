//! The act of a GitHub post, on its own: `prw` run as a program with real git and the fake gh logging every call. Each
//! reply the fix session wrote is posted once, in its thread, after the push, as a comment and never as a review with
//! a verdict, also on a PR whose rule says Comments only.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{picture, remote, send, stage};
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "rules": [{"repo": "acme/orders", "review_level": "comments"}],
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn posts(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("addPullRequestReviewThreadReply"))
        .collect()
}

fn world(s: &Sandbox) {
    s.world(
        &json!({"answers": [
            thread_quiet(),
            answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
        ]})
        .to_string(),
    );
}

fn reply(s: &Sandbox, thread: &str, text: &str) {
    let run = s.prw(&["reply", "orders", "167", thread, text]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
}

#[test]
fn each_reply_is_posted_once_in_its_thread_after_the_push_as_a_comment() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    reply(&s, "t-1", "Fixed: renamed it.");
    reply(&s, "t-2", "Left as it is, the test needs it.");
    stage(&s, "fix.txt", "the fix\n");
    assert!(posts(&s).is_empty(), "nothing is posted before the push");

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "pushed");

    let posted = posts(&s);
    assert_eq!(posted.len(), 2, "{posted:?}");
    assert!(posted[0].contains("t-1") && posted[0].contains("Fixed: renamed it."));
    assert!(posted[1].contains("t-2") && posted[1].contains("Left as it is"));
    for call in &posted {
        assert_eq!(
            call.matches("🤖 Written by AI. It can be wrong.").count(),
            1,
            "{call}"
        );
    }
    let calls: Vec<String> = s.gh_calls().iter().map(|c| c.join(" ")).collect();
    assert!(
        calls
            .iter()
            .all(|call| !call.contains("addPullRequestReview(")
                && !call.contains("pr review")
                && !call.contains("APPROVE")
                && !call.contains("REQUEST_CHANGES")),
        "a reply is a comment, never a review: {calls:?}"
    );
    // a later check with nothing new posts nothing again
    let again = s.prw(&["check", "--once"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(posts(&s).len(), 2);
}

#[test]
fn no_reply_is_posted_when_the_push_is_refused() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    reply(&s, "t-1", "Fixed: renamed it.");
    stage(&s, "fix.txt", "the fix\n");
    remote.teammate_pushes(&s);

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "lease_lost");
    assert!(posts(&s).is_empty(), "{:?}", s.gh_calls());
    let _: Value = run.json();
}

#[test]
fn a_draft_posted_by_the_card_goes_up_once_as_a_comment_and_the_push_does_not_post_it_again() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    let folder = stage(&s, "fix.txt", "the fix\n");
    let word = s.prw(&[
        "comment",
        "orders",
        "167",
        "t-1",
        "fixed",
        "renamed",
        "--reply",
        "Fixed: renamed it.",
        "--folder",
        folder.to_str().unwrap(),
    ]);
    assert_eq!(word.code, 0, "{}", word.err);
    assert!(posts(&s).is_empty(), "a draft is not posted by writing it");

    let server = Server::start(&s, &[]);
    let body = json!({"repo": "orders", "pr": 167, "id": "t-1"});
    let first = server.api("POST", "/api/teamcomments/post", &body);
    assert_eq!(first.json()["ok"], true, "{}", first.body);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let said = status["myPrs"][0]["fromReviewers"]["threads"][0]["said"].clone();
    assert!(
        said["posted"].is_string(),
        "the card says when it went up: {said}"
    );
    assert_eq!(said["unsure"], false, "{said}");
    let again = server.api("POST", "/api/teamcomments/post", &body);
    assert_eq!(again.json()["ok"], false, "{}", again.body);
    let nothing = server.api(
        "POST",
        "/api/teamcomments/post",
        &json!({"repo": "orders", "pr": 167, "id": "t-2"}),
    );
    assert_eq!(nothing.json()["ok"], false, "no draft, no post");
    server.stop();
    assert_eq!(posts(&s).len(), 1, "{:?}", posts(&s));

    let pushed = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(pushed.json()["outcome"], "pushed");
    let posted = posts(&s);
    assert_eq!(posted.len(), 1, "the push posts nothing twice: {posted:?}");
    assert!(posted[0].contains("t-1") && posted[0].contains("Fixed: renamed it."));
    let calls: Vec<String> = s.gh_calls().iter().map(|c| c.join(" ")).collect();
    assert!(
        calls
            .iter()
            .all(|call| !call.contains("addPullRequestReview(")
                && !call.contains("APPROVE")
                && !call.contains("REQUEST_CHANGES")),
        "a reply is a comment, never a review: {calls:?}"
    );
}
