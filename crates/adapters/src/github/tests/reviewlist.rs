use prw_core::githost::HostReview;
use serde_json::json;

use super::ReviewList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!([
        {"id": 9001, "user": {"login": "ann"}, "state": "APPROVED", "commit_id": "abc1234",
         "submitted_at": "2026-12-09T10:00:00Z", "body": "Looks right."},
        {"id": 9002, "user": {"login": "bob"}, "body": null}
    ])
    .to_string();
    assert_eq!(
        ReviewList::read(&text).expect("the reviews"),
        [
            HostReview {
                id: 9001,
                by: Some("ann".into()),
                state: "APPROVED".into(),
                commit: "abc1234".into(),
                submitted: "2026-12-09T10:00:00Z".into(),
                body: "Looks right.".into(),
            },
            HostReview {
                id: 9002,
                by: Some("bob".into()),
                ..HostReview::default()
            },
        ]
    );
}

#[test]
fn a_review_with_no_user_has_no_login() {
    let text = json!([{"id": 9003, "user": null, "state": "COMMENTED"}]).to_string();
    let read = ReviewList::read(&text).expect("the reviews");
    assert_eq!(read[0].by, None);
}

#[test]
fn a_review_with_no_numeric_id_is_an_error() {
    let text = json!([{"id": "R_1", "user": {"login": "ann"}}]).to_string();
    assert!(ReviewList::read(&text).is_err());
}
