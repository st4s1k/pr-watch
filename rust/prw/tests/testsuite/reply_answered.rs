//! A due reply whose thread GitHub shows as answered by you is dropped, not kept for ever: the next reply of the PR
//! posts. `prw` as a program with real git on a temp remote and the fake gh.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{picture, remote, send, stage};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn posts(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("addPullRequestReviewThreadReply"))
        .collect()
}

#[test]
fn a_due_reply_on_an_answered_thread_is_dropped_and_the_next_reply_posts() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            answer(
                &["api", "graphql"],
                &["node(id: $thread)", "thread=t-1"],
                json!({"data": {"node": {"isResolved": false, "comments": {"nodes": [
                    {"createdAt": "2020-01-01T00:00:00Z", "author": {"login": "ann"}},
                    {"createdAt": "2030-01-01T00:00:00Z", "author": {"login": "me"}}]}}}})
                .to_string(),
            ),
            thread_quiet(),
            answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
        ]})
        .to_string(),
    );
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    for (thread, text) in [("t-1", "Fixed: renamed it."), ("t-2", "Fixed: moved it.")] {
        let run = s.prw(&["reply", "orders", "167", thread, text]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    stage(&s, "fix.txt", "the fix\n");

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "pushed");
    let posted = posts(&s);
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert!(posted[0].contains("thread=t-2"), "{posted:?}");

    // nothing stays due: a later check tries nothing again
    let _ = s.prw(&["check", "--once"]);
    assert_eq!(posts(&s).len(), 1, "{:?}", posts(&s));
    let late = s.prw(&["reply", "orders", "167", "t-1", "--drop"]);
    assert_eq!(late.code, 1, "{}", late.out);
    assert!(late.err.contains("no drafted reply"), "{}", late.err);
}
