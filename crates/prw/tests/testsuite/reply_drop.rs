//! `prw reply <repo> <pr> <id> --drop` takes back the reply drafted for a teammate's comment: the push posts nothing
//! for it and `prw open` no longer shows it. A comment with no draft is told so and nothing changes; a posted reply
//! stays.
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
fn a_dropped_draft_is_not_posted_by_the_push_and_a_posted_reply_cannot_be_dropped() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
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

    let drop = s.prw(&["reply", "orders", "167", "t-1", "--drop"]);
    assert_eq!(drop.code, 0, "{}", drop.err);
    let open = s.prw(&["open", "orders", "167"]).out;
    assert_eq!(open.matches("Your drafted reply").count(), 1, "{open}");
    assert!(open.contains("Fixed: moved it."), "{open}");

    // no draft on it now: told so, and the other draft stays
    let none = s.prw(&["reply", "orders", "167", "t-1", "--drop"]);
    assert_eq!(
        (none.code, none.err.lines().count()),
        (1, 1),
        "{}",
        none.err
    );
    assert!(none.err.contains("no drafted reply on t-1"), "{}", none.err);
    assert_eq!(
        s.prw(&["open", "orders", "167"])
            .out
            .matches("Your drafted reply")
            .count(),
        1
    );

    stage(&s, "fix.txt", "the fix\n");
    let pushed = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(pushed.json()["outcome"], "pushed");
    let posted = posts(&s);
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert!(posted[0].contains("thread=t-2"), "{posted:?}");

    // posted: it stays
    let late = s.prw(&["reply", "orders", "167", "t-2", "--drop"]);
    assert_eq!(late.code, 1, "{}", late.out);
    assert!(late.err.contains("posted"), "{}", late.err);
}
