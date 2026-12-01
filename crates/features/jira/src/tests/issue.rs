use mockall::predicate::eq;
use prw_core::jirarest::MockJiraRest;
use serde_json::json;

use super::*;

const TRANSITIONS: &str = "/rest/api/3/issue/PRJ-1/transitions";

#[test]
fn every_page_of_comments_is_read() {
    let mut rest = MockJiraRest::new();
    for (start, id) in [(0, "1"), (1, "2")] {
        rest.expect_get()
            .with(eq(format!(
                "/rest/api/3/issue/PRJ-1/comment?startAt={start}&maxResults=100&orderBy=-created"
            )))
            .returning(move |_| Ok(json!({"comments": [{"id": id}], "total": 2})));
    }
    let found = Issue::of(&rest, "PRJ-1").comments().unwrap();
    assert_eq!(found, vec![json!({"id": "1"}), json!({"id": "2"})]);
}

#[test]
fn a_move_sends_its_transition_id_once() {
    let mut rest = MockJiraRest::new();
    rest.expect_post()
        .with(eq(TRANSITIONS), eq(json!({"transition": {"id": "31"}})))
        .times(1)
        .returning(|_, _| Ok(json!(null)));
    Issue::of(&rest, "PRJ-1").transition("31").unwrap();
}

#[test]
fn a_move_jira_refuses_with_a_400_names_the_fields_it_needs() {
    let mut rest = MockJiraRest::new();
    rest.expect_post().returning(|_, _| {
        Err(Fail::Failed {
            status: Some(400),
            line: "HTTP 400".into(),
        })
    });
    rest.expect_get()
        .with(eq(format!(
            "{TRANSITIONS}?transitionId=21&expand=transitions.fields"
        )))
        .returning(|_| {
            Ok(json!({"transitions": [{"id": "21", "fields": {
                "timetracking": {"required": true, "name": "Time spent"},
                "comment": {"required": false, "name": "Comment"}}}]}))
        });
    let refused = Issue::of(&rest, "PRJ-1")
        .transition("21")
        .unwrap_err()
        .to_string();
    assert_eq!(refused, "HTTP 400; the move needs: Time spent");
}
