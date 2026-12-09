use prw_core::githost::HostComment;
use serde_json::json;

use super::CommentList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!([
        {"id": 55, "user": {"login": "me"}, "body": "Rebased on main."},
        {"id": 56}
    ])
    .to_string();
    assert_eq!(
        CommentList::read(&text).expect("the comments"),
        [
            HostComment {
                id: 55,
                by: Some("me".into()),
                body: "Rebased on main.".into(),
            },
            HostComment {
                id: 56,
                ..HostComment::default()
            },
        ]
    );
}

#[test]
fn a_comment_with_no_numeric_id_is_an_error() {
    assert!(CommentList::read(&json!([{"body": "x"}]).to_string()).is_err());
}
