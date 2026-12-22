use std::ops::Range;

use serde_json::{json, Value};
use testkit::Whole;

use super::{Checked, RemotePr};

const HEAD: &str = "h301";

fn check(at: usize) -> Value {
    json!({
        "__typename": "CheckRun",
        "name": format!("job{at}"),
        "detailsUrl": null,
        "startedAt": null,
        "completedAt": null,
        "status": "COMPLETED",
        "conclusion": "SUCCESS",
        "isRequired": true
    })
}

fn contexts(total: usize, next: Option<&str>, held: Range<usize>) -> Value {
    let nodes: Vec<Value> = held.map(check).collect();
    json!({
        "totalCount": total,
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": nodes
    })
}

fn pull(contexts: &Value) -> Result<RemotePr, serde_json::Error> {
    let mut node = Whole::pr();
    node["commits"]["nodes"][0]["commit"] =
        json!({"oid": HEAD, "statusCheckRollup": {"contexts": contexts}});
    RemotePr::read(&node)
}

fn page(oid: &str, contexts: &Value) -> Checked {
    serde_json::from_value(json!({"oid": oid, "statusCheckRollup": {"contexts": contexts}}))
        .expect("a page of checks")
}

fn first_of_130() -> RemotePr {
    pull(&contexts(130, Some("c1"), 0..100)).expect("a first page with a cursor")
}

#[test]
fn a_first_page_of_100_checks_of_130_with_a_cursor_reads_and_owes_more() {
    let pull = first_of_130();
    assert_eq!(pull.contexts().len(), 100);
    assert_eq!(pull.checks_owed(), Some("c1"));
}

#[test]
fn the_last_page_makes_the_checks_whole_and_owes_nothing() {
    let mut pull = first_of_130();
    pull.add_checks(page(HEAD, &contexts(130, None, 100..130)))
        .expect("the last page");
    assert_eq!(pull.contexts().len(), 130);
    assert_eq!(pull.contexts()[129].name(), "job129");
    assert_eq!(pull.checks_owed(), None);
}

#[test]
fn a_last_page_short_of_the_count_is_an_error_naming_both() {
    let mut pull = first_of_130();
    let why = pull
        .add_checks(page(HEAD, &contexts(130, None, 100..129)))
        .expect_err("129 of 130");
    assert!(why.to_string().contains("129 of 130"), "{why}");
}

#[test]
fn a_cut_page_with_no_cursor_is_an_error() {
    let why = pull(&contexts(130, None, 0..100)).expect_err("100 of 130");
    assert!(why.to_string().contains("100 of 130"), "{why}");
}

#[test]
fn a_page_of_another_head_is_an_error() {
    let mut pull = first_of_130();
    let why = pull
        .add_checks(page("h302", &contexts(130, None, 100..130)))
        .expect_err("the head moved");
    assert!(why.to_string().contains("h302"), "{why}");
}

#[test]
fn a_whole_page_with_no_page_info_reads_as_before() {
    let mut whole = contexts(2, None, 0..2);
    whole.as_object_mut().expect("contexts").remove("pageInfo");
    let pull = pull(&whole).expect("a whole page");
    assert_eq!(pull.contexts().len(), 2);
    assert_eq!(pull.checks_owed(), None);
}

fn first_say(published: Value) -> Result<String, serde_json::Error> {
    let mut node = Whole::pr();
    let say = &mut node["reviewThreads"]["nodes"][0]["comments"]["nodes"][0];
    say["createdAt"] = json!("2026-11-02T10:00:00Z");
    say["publishedAt"] = published;
    let pull = RemotePr::read(&node)?;
    Ok(pull.review_threads.nodes[0].comments.nodes[0]
        .sent_at()
        .to_string())
}

#[test]
fn a_thread_comment_is_sent_when_it_was_published() {
    assert_eq!(
        first_say(json!("2026-11-02T10:30:00Z")).expect("a whole node"),
        "2026-11-02T10:30:00Z"
    );
}

#[test]
fn a_thread_comment_with_no_published_time_is_sent_when_it_was_created() {
    assert_eq!(
        first_say(Value::Null).expect("a whole node"),
        "2026-11-02T10:00:00Z"
    );
}
