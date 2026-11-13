use serde_json::json;

use super::*;

#[test]
fn a_word_of_someone_else_counts_and_yours_a_bots_and_a_bare_approval_do_not() {
    let pull = json!({
        "comments": {"nodes": [
            {"createdAt": "2", "body": "done", "author": {"login": "eve"}},
            {"createdAt": "9", "body": "mine", "author": {"login": "me"}},
            {"createdAt": "8", "body": "built", "author": {"login": "ci[bot]", "__typename": "Bot"}},
        ]},
        "reviews": {"nodes": [
            {"state": "APPROVED", "body": "", "submittedAt": "7", "author": {"login": "ann"}},
            {"state": "COMMENTED", "body": "", "submittedAt": "5", "author": {"login": "bob"}},
        ]},
        "reviewThreads": {"nodes": [
            {"last": {"nodes": [{"author": {"login": "eve"}, "createdAt": "6"}]}},
        ]},
    });
    let said = said(&pull, "me");
    let found: Vec<(&str, &str)> = said
        .iter()
        .map(|s| (s.by.as_str(), s.at.as_str()))
        .collect();
    assert_eq!(found, [("bob", "5"), ("eve", "6")]);
}

#[test]
fn a_thread_of_yours_someone_else_resolved_is_listed_with_who() {
    let pull = json!({"reviewThreads": {"nodes": [
        {"id": "a", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "b", "isResolved": true, "resolvedBy": {"login": "me"}, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "c", "isResolved": true, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "d", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "bob"}}]}},
        {"id": "e", "isResolved": false, "comments": {"nodes": [{"author": {"login": "me"}}]}},
    ]}});
    let found: Vec<(String, String)> = resolved(&pull, "me")
        .into_iter()
        .map(|one| (one.id, one.by))
        .collect();
    assert_eq!(
        found,
        [
            ("a".to_string(), "eve".to_string()),
            ("c".to_string(), "someone".to_string())
        ]
    );
}
