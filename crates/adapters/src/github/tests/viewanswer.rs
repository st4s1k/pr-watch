use prw_core::githost::{Check, Detail, FileChange, Remark, Summary, Verdict};
use prw_types::PrNumber;
use serde_json::json;

use super::ViewAnswer;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let view = json!({
        "title": "Add totals", "state": "OPEN", "author": {"login": "ann"},
        "headRefName": "PRJ-1-totals", "baseRefName": "main", "body": "Adds totals.",
        "headRefOid": "abc123", "isDraft": true, "mergedAt": null,
        "url": "https://github.com/acme/orders/pull/1", "mergeStateStatus": "CLEAN",
        "reviewRequests": {"nodes": [
            {"requestedReviewer": {"login": "bob"}},
            {"requestedReviewer": {}}
        ]},
        "files": {"totalCount": 240, "nodes": [{"path": "a.rs", "additions": 3, "deletions": 1}, {"path": "b.rs"}]},
        "comments": {"nodes": [{"databaseId": 511, "author": {"login": "carl"}, "body": "Nice."}]},
        "reviews": {"nodes": [{"databaseId": 611, "author": {"login": "bob"}, "state": "APPROVED", "body": ""}]}
    });
    let checks = vec![Check {
        name: "build".into(),
        ..Check::default()
    }];
    let summary = Summary {
        state: "OPEN".into(),
        author: "ann".into(),
        base: "main".into(),
        body: "Adds totals.".into(),
        requested: vec!["bob".into()],
    };
    assert_eq!(ViewAnswer::summary(&view), summary);
    assert_eq!(
        ViewAnswer::detail(&view, checks.clone()),
        Detail {
            summary,
            title: "Add totals".into(),
            head: "PRJ-1-totals".into(),
            head_oid: "abc123".into(),
            draft: true,
            merged_at: None,
            url: "https://github.com/acme/orders/pull/1".into(),
            merge_state: "CLEAN".into(),
            files: vec![
                FileChange {
                    path: "a.rs".into(),
                    added: 3,
                    removed: 1,
                },
                FileChange {
                    path: "b.rs".into(),
                    ..FileChange::default()
                },
            ],
            files_counted: 240,
            comments: vec![Remark {
                id: 511,
                by: "carl".into(),
                body: "Nice.".into(),
            }],
            reviews: vec![Verdict {
                id: 611,
                by: "bob".into(),
                state: "APPROVED".into(),
                body: String::new(),
            }],
            checks,
        }
    );
    assert_eq!(ViewAnswer::summary(&json!({})), Summary::default());
}

#[test]
fn the_detail_query_aliases_no_field_to_conclusion_and_asks_for_required() {
    let fields = ViewAnswer::detail_fields(PrNumber::new(42));
    assert!(!fields.contains("conclusion: "), "{fields}");
    assert!(
        fields.contains("isRequired(pullRequestNumber: 42)"),
        "{fields}"
    );
    assert!(fields.contains("headRefOid"), "{fields}");
    assert!(fields.contains("databaseId"), "{fields}");
    assert!(
        fields.contains("files(first: 100) { totalCount"),
        "{fields}"
    );
}
