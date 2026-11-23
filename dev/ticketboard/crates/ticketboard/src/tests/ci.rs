use serde_json::json;

use crate::facts::Review;

#[test]
fn githubs_graphql_answer_as_plain_facts() {
    let raw = json!({"data": {"repository": {"pullRequest": {
        "author": {"login": "dev-one"}, "reviewDecision": "CHANGES_REQUESTED",
        "latestOpinionatedReviews": {"nodes": [{"state": "APPROVED", "author": {"login": "rev-a"}},
            {"state": "CHANGES_REQUESTED", "author": {"login": "rev-b"}}]},
        "reviewThreads": {"nodes": [
            {"isResolved": false, "comments": {"nodes": [{"author": {"login": "rev-b"}}]}},
            {"isResolved": false, "comments": {"nodes": [{"author": {"login": "dev-one"}}]}},
            {"isResolved": true, "comments": {"nodes": [{"author": {"login": "rev-a"}}]}}]},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
            {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true},
            {"__typename": "CheckRun", "name": "scan", "status": "IN_PROGRESS", "conclusion": null, "isRequired": false},
            {"__typename": "CheckRun", "name": "old", "status": "COMPLETED", "conclusion": "CANCELLED", "isRequired": false},
            {"__typename": "StatusContext", "context": "stale-main", "state": "SUCCESS", "isRequired": true}]}}}}]},
    }}}});
    let info = Review::of(&raw);
    let checks: Vec<(&str, &str, bool)> = info
        .checks
        .iter()
        .map(|c| (c.name.as_str(), c.bucket.as_str(), c.required))
        .collect();
    assert_eq!(
        checks,
        [
            ("test", "fail", true),
            ("scan", "pending", false),
            ("old", "cancel", false),
            ("stale-main", "pass", true)
        ]
    );
    assert_eq!(
        (
            info.decision.as_str(),
            info.approvals,
            info.changes,
            info.threads,
            info.comments
        ),
        ("CHANGES_REQUESTED", 1, 1, 2, 1)
    );
    assert_eq!(Review::of(&json!({"errors": ["no"]})), Review::default());
}
