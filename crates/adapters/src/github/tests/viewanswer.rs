use prw_core::githost::{Check, Detail, FileChange, Remark, Summary, Verdict};
use serde_json::json;

use super::ViewAnswer;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!({
        "title": "Add totals", "state": "OPEN", "author": {"login": "ann"},
        "headRefName": "PRJ-1-totals", "baseRefName": "main", "body": "Adds totals.",
        "reviewRequests": [{"login": "bob"}, {"name": "a team"}],
        "files": [{"path": "a.rs", "additions": 3, "deletions": 1}, {"path": "b.rs"}],
        "comments": [{"author": {"login": "carl"}, "body": "Nice."}],
        "reviews": [{"author": {"login": "bob"}, "state": "APPROVED", "body": ""}],
        "statusCheckRollup": [{"name": "build", "conclusion": "FAILURE"}, {"context": "ci"}]
    })
    .to_string();
    let summary = Summary {
        state: "OPEN".into(),
        author: "ann".into(),
        base: "main".into(),
        body: "Adds totals.".into(),
        requested: vec!["bob".into()],
    };
    assert_eq!(ViewAnswer::summary(&text).expect("the summary"), summary);
    assert_eq!(
        ViewAnswer::detail(&text).expect("the detail"),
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
    assert_eq!(
        ViewAnswer::summary("{}").expect("an empty summary"),
        Summary::default()
    );
}
