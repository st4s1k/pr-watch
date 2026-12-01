use mockall::predicate::eq;
use prw_core::jira::Wrote;
use prw_core::jirarest::MockJiraRest;
use serde_json::json;

use super::*;
use crate::docs::{comment, heading, paragraph};

fn reads(path: &'static str) -> MockJiraRest {
    let mut rest = MockJiraRest::new();
    rest.expect_get()
        .with(eq(path))
        .times(1)
        .returning(|_| Ok(json!({"asked": true})));
    rest
}

#[test]
fn each_read_asks_its_own_path_once() {
    let asked = json!({"asked": true});
    let rest = reads("/rest/api/3/myself");
    assert_eq!(JiraTracker::of(&rest).myself().unwrap(), asked);
    let rest = reads("/rest/api/3/issue/PRJ-1?fields=status");
    assert_eq!(
        JiraTracker::of(&rest).story("PRJ-1", "status").unwrap(),
        asked
    );
    let rest = reads("/rest/api/3/issue/PRJ-1/comment/7");
    assert_eq!(
        JiraTracker::of(&rest).comment_by_id("PRJ-1", "7").unwrap(),
        asked
    );
    let rest = reads("/rest/api/3/issue/PRJ-1/transitions");
    assert_eq!(JiraTracker::of(&rest).transitions("PRJ-1").unwrap(), asked);
    let rest = reads("/rest/api/3/user/search?query=Ann");
    assert_eq!(JiraTracker::of(&rest).people("Ann").unwrap(), asked);
}

#[test]
fn a_comment_and_its_edit_each_send_their_path_and_body_once() {
    let mut rest = MockJiraRest::new();
    rest.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-1/comment"),
            eq(json!({"body": 1})),
        )
        .times(1)
        .returning(|_, _| Ok(json!({"id": "77"})));
    rest.expect_put()
        .with(
            eq("/rest/api/3/issue/PRJ-1/comment/77"),
            eq(json!({"body": 2})),
        )
        .times(1)
        .returning(|_, _| Ok(json!({"id": "77"})));
    let tracker = JiraTracker::of(&rest);
    tracker.comment("PRJ-1", &json!({"body": 1})).unwrap();
    tracker
        .edit_comment("PRJ-1", "77", &json!({"body": 2}))
        .unwrap();
}

#[test]
fn a_move_and_a_worklog_are_sent_once_and_the_site_is_the_transports() {
    let mut rest = MockJiraRest::new();
    rest.expect_site().returning(|| "https://jira.test".into());
    rest.expect_post()
        .with(
            eq("/rest/api/3/issue/PRJ-1/transitions"),
            eq(json!({"transition": {"id": "31"}})),
        )
        .times(1)
        .returning(|_, _| Ok(json!(null)));
    rest.expect_log_request()
        .with(eq("PRJ-1"), eq(json!({"timeSpentSeconds": 60})))
        .times(1)
        .returning(|_, _| Ok(Wrote::Posted("900".into())));
    let tracker = JiraTracker::of(&rest);
    assert_eq!(tracker.site(), "https://jira.test");
    tracker.move_to("PRJ-1", "31").unwrap();
    let wrote = tracker
        .work_log("PRJ-1", &json!({"timeSpentSeconds": 60}))
        .unwrap();
    assert!(matches!(wrote, Wrote::Posted(id) if id == "900"));
}

#[test]
fn the_comments_and_the_status_comment_are_read_from_the_newest_page_on() {
    let mut rest = MockJiraRest::new();
    rest.expect_get()
        .with(eq(
            "/rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
        ))
        .returning(|_| {
            let status = comment("5", &[heading("Status"), paragraph("built")]);
            Ok(json!({"comments": [status], "total": 1}))
        });
    let tracker = JiraTracker::of(&rest);
    assert_eq!(tracker.comments("PRJ-1").unwrap().len(), 1);
    assert_eq!(tracker.status_comment("PRJ-1").unwrap().unwrap()["id"], "5");
}
