use prw_core::githost::LineComment;
use serde_json::json;

use super::LineList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!([
        {"id": 44, "pull_request_review_id": 9, "path": "a.rs", "line": 12, "user": {"login": "ann"}, "body": "Why?"},
        {"path": "b.rs", "line": null, "author": {"login": "bob"}, "user": {"login": "x"}},
        {}
    ])
    .to_string();
    assert_eq!(
        LineList::read(&text).expect("the comments"),
        [
            LineComment {
                id: 44,
                review: 9,
                path: "a.rs".into(),
                line: 12,
                by: "ann".into(),
                body: "Why?".into(),
            },
            LineComment {
                path: "b.rs".into(),
                by: "bob".into(),
                ..LineComment::default()
            },
            LineComment::default(),
        ]
    );
}
