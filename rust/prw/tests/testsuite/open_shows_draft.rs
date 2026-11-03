//! `prw open` shows a teammate's comment with the reply drafted for it under it, until the push posts that reply.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{picture, remote, send, stage};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn open(s: &Sandbox) -> String {
    let run = s.prw(&["open", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.out
}

#[test]
fn a_drafted_reply_shows_under_its_comment_until_the_push_posts_it() {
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

    let before = open(&s);
    assert!(before.contains("t-1 comment by"), "{before}");
    assert!(!before.contains("Your drafted reply"), "{before}");

    let long = "x".repeat(400);
    let run = s.prw(&["reply", "orders", "167", "t-1", &long]);
    assert_eq!(run.code, 0, "{}", run.err);
    let drafted = open(&s);
    let lines: Vec<&str> = drafted.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("t-1 comment by"))
        .unwrap();
    let expected = format!("  Your drafted reply: {}…", "x".repeat(300));
    assert_eq!(lines[at + 1], expected, "{drafted}");
    assert_eq!(
        drafted.matches("Your drafted reply").count(),
        1,
        "{drafted}"
    );

    stage(&s, "fix.txt", "the fix\n");
    let pushed = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(pushed.json()["outcome"], "pushed");
    let after = open(&s);
    assert!(after.contains("t-1 comment by"), "{after}");
    assert!(!after.contains("Your drafted reply"), "{after}");
}
