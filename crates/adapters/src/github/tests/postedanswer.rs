use prw_core::githost::{Post, Posted};
use serde_json::json;

use super::PostedAnswer;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!({"data": {"repository": {"pullRequest": {
        "reviews": {"nodes": [{"id": "PRR_1", "databaseId": 8001, "author": {"login": "me"},
            "state": "DISMISSED", "isMinimized": true, "body": "Checks ran."}]},
        "comments": {"nodes": [{"id": "IC_2", "author": null}]}}}}})
    .to_string();
    assert_eq!(
        PostedAnswer::read(&text).expect("the posts"),
        Posted {
            reviews: vec![Post {
                node: "PRR_1".into(),
                id: Some(8001),
                by: Some("me".into()),
                state: "DISMISSED".into(),
                hidden: true,
                body: "Checks ran.".into(),
            }],
            comments: vec![Post {
                node: "IC_2".into(),
                ..Post::default()
            }],
        }
    );
}

#[test]
fn an_answer_with_no_pr_has_no_posts() {
    let text = json!({"data": {"repository": null}}).to_string();
    assert_eq!(
        PostedAnswer::read(&text).expect("no posts"),
        Posted::default()
    );
}
