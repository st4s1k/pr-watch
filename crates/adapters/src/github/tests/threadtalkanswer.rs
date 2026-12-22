use prw_core::githost::ThreadTalk;
use serde_json::{json, Value};

use super::ThreadTalkAnswer;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let node = json!({"isResolved": true, "comments": {"nodes": [
        {"createdAt": "1970-01-01T00:01:00Z", "author": {"login": "ann"}, "body": "hi"},
        {"author": null}
    ]}});
    assert_eq!(
        ThreadTalkAnswer::read(&node),
        Some(ThreadTalk {
            resolved: true,
            said: vec![("ann".into(), 60), (String::new(), 0)],
            bodies: vec!["hi".into(), String::new()],
        })
    );
    assert_eq!(
        ThreadTalkAnswer::read(&json!({})),
        Some(ThreadTalk::default())
    );
}

#[test]
fn a_comment_counts_from_when_it_was_published_and_else_from_when_it_was_created() {
    let node = json!({"comments": {"nodes": [
        {"createdAt": "1970-01-01T00:01:00Z", "publishedAt": "1970-01-01T00:03:00Z", "author": {"login": "ann"}},
        {"createdAt": "1970-01-01T00:02:00Z", "publishedAt": null, "author": {"login": "bob"}}
    ]}});
    assert_eq!(
        ThreadTalkAnswer::read(&node).map(|talk| talk.said),
        Some(vec![("ann".into(), 180), ("bob".into(), 120)])
    );
}

#[test]
fn a_null_node_is_no_thread() {
    assert_eq!(ThreadTalkAnswer::read(&Value::Null), None);
}
