use prw_core::githost::{Check, Detail, FileChange, Remark, Summary, Verdict};
use serde_json::json;

use super::ViewAnswer;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let view = json!({
        "title": "Add totals", "state": "OPEN", "author": {"login": "ann"},
        "headRefName": "PRJ-1-totals", "baseRefName": "main", "body": "Adds totals.",
        "reviewRequests": {"nodes": [
            {"requestedReviewer": {"login": "bob"}},
            {"requestedReviewer": {}}
        ]},
        "files": {"nodes": [{"path": "a.rs", "additions": 3, "deletions": 1}, {"path": "b.rs"}]},
        "comments": {"nodes": [{"author": {"login": "carl"}, "body": "Nice."}]},
        "reviews": {"nodes": [{"author": {"login": "bob"}, "state": "APPROVED", "body": ""}]},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
            {"name": "build", "conclusion": "FAILURE"}, {}
        ]}}}}]}
    });
    let summary = Summary {
        state: "OPEN".into(),
        author: "ann".into(),
        base: "main".into(),
        body: "Adds totals.".into(),
        requested: vec!["bob".into()],
    };
    assert_eq!(ViewAnswer::summary(&view), summary);
    assert_eq!(
        ViewAnswer::detail(&view),
        Detail {
            summary,
            title: "Add totals".into(),
            head: "PRJ-1-totals".into(),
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
            comments: vec![Remark {
                by: "carl".into(),
                body: "Nice.".into(),
            }],
            reviews: vec![Verdict {
                by: "bob".into(),
                state: "APPROVED".into(),
                body: String::new(),
            }],
            checks: vec![
                Check {
                    name: "build".into(),
                    conclusion: "FAILURE".into(),
                },
                Check::default(),
            ],
        }
    );
    assert_eq!(ViewAnswer::summary(&json!({})), Summary::default());
}

#[test]
fn the_detail_query_aliases_no_field_to_conclusion() {
    assert!(!ViewAnswer::DETAIL.contains("conclusion: "));
}

#[test]
fn a_status_context_reads_its_state_as_its_conclusion() {
    let view = json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"name": "ci/legacy", "state": "SUCCESS"},
        {"name": "build", "conclusion": "FAILURE"}
    ]}}}}]}});
    let checks = ViewAnswer::detail(&view).checks;
    assert_eq!(
        checks,
        vec![
            Check {
                name: "ci/legacy".into(),
                conclusion: "SUCCESS".into(),
            },
            Check {
                name: "build".into(),
                conclusion: "FAILURE".into(),
            },
        ]
    );
}
