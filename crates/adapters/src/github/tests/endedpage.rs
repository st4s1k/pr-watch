use prw_core::githost::EndedPr;
use prw_types::PrNumber;
use serde_json::{json, Value};

use super::EndedPage;

fn page(nodes: &Value, more: bool, cursor: &Value) -> String {
    json!({"data": {"search": {
        "pageInfo": {"hasNextPage": more, "endCursor": cursor},
        "nodes": nodes,
    }}})
    .to_string()
}

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = page(
        &json!([
            {"number": 214, "title": "Add retry", "url": "https://x/acme/harbor/pull/214",
             "closedAt": "2026-11-16T10:00:00Z", "mergedAt": "2026-11-16T10:00:00Z",
             "headRefName": "PRJ-2-retry", "body": "Closes PRJ-3",
             "repository": {"nameWithOwner": "acme/harbor"}},
            {"number": 215, "mergedAt": null, "repository": {"nameWithOwner": "acme/harbor"}}
        ]),
        false,
        &Value::Null,
    );
    assert_eq!(
        EndedPage::read(&text).expect("the page").prs,
        [
            EndedPr {
                repo: "acme/harbor".into(),
                number: PrNumber::new(214),
                title: "Add retry".into(),
                url: "https://x/acme/harbor/pull/214".into(),
                head: "PRJ-2-retry".into(),
                body: "Closes PRJ-3".into(),
                closed: "2026-11-16T10:00:00Z".into(),
                merged: Some("2026-11-16T10:00:00Z".into()),
            },
            EndedPr {
                repo: "acme/harbor".into(),
                number: PrNumber::new(215),
                ..EndedPr::default()
            },
        ]
    );
}

#[test]
fn a_node_with_no_number_is_left_out() {
    let text = page(
        &json!([
            {"title": "no number", "repository": {"nameWithOwner": "acme/harbor"}},
            {"number": 3},
            {}
        ]),
        false,
        &Value::Null,
    );
    assert_eq!(EndedPage::read(&text).expect("the page").prs, []);
}

#[test]
fn the_next_page_is_named_only_when_there_is_one() {
    let next = |more, cursor| {
        EndedPage::read(&page(&json!([]), more, &cursor))
            .expect("the page")
            .next
    };
    assert_eq!(next(true, json!("c2")), Some("c2".to_string()));
    assert_eq!(next(false, json!("c2")), None);
    assert_eq!(next(true, Value::Null), None);
    assert!(EndedPage::read("not json").is_err());
}
