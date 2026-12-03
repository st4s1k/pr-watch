use std::sync::{Arc, Mutex};

use prw_core::jirarest::MockJiraRest;
use serde_json::json;

use super::*;

type Sent = Arc<Mutex<Vec<Value>>>;

fn rest(assignee: &str, labels: &[&str], found: Value) -> (MockJiraRest, Sent) {
    let (assignee, labels) = (assignee.to_string(), json!(labels));
    let mut rest = MockJiraRest::new();
    rest.expect_site().returning(|| "https://jira.test".into());
    rest.expect_get().returning(move |path| {
        Ok(match path {
            "/rest/api/3/issue/createmeta/PRJ/issuetypes" => {
                json!({"issueTypes": [{"id": "10", "name": "Task"}]})
            }
            "/rest/api/3/issue/createmeta/PRJ/issuetypes/10?maxResults=200" => {
                json!({"fields": [{"fieldId": "labels", "name": "Labels",
                    "schema": {"type": "array", "items": "string"}}]})
            }
            "/rest/api/3/issue/PRJ-5" => json!({"fields": {"labels": labels}}),
            "/rest/api/3/myself" => json!({"accountId": "me-1"}),
            "/rest/api/3/issue/PRJ-100?fields=assignee" => {
                json!({"fields": {"assignee": {"accountId": assignee}}})
            }
            other => panic!("not asked of Jira: {other}"),
        })
    });
    rest.expect_search().returning(move |_| Ok(found.clone()));
    let sent = Sent::default();
    let seen = Arc::clone(&sent);
    rest.expect_post().returning(move |path, body| {
        seen.lock()
            .unwrap()
            .push(json!({"path": path, "body": body}));
        Ok(json!({"key": "PRJ-9"}))
    });
    (rest, sent)
}

fn create<'a>(rest: &'a MockJiraRest, text: &str) -> Create<'a> {
    Create {
        rest,
        project: "PRJ".into(),
        kind: "Task".into(),
        sibling: "PRJ-5".into(),
        summary: "A task".into(),
        text: text.into(),
        parent: Some("PRJ-100"),
        labels: None,
        relates: None,
        dry_run: false,
    }
}

fn made(assignee: &str, labels: &[&str], text: &str, kept: Option<&str>) -> (String, Value) {
    let (rest, sent) = rest(assignee, labels, json!({"issues": []}));
    let mut asked = create(&rest, text);
    asked.labels = kept;
    let out = asked.make().unwrap();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1, "one write");
    assert_eq!(sent[0]["path"], "/rest/api/3/issue");
    (out, sent[0]["body"]["fields"].clone())
}

#[test]
fn a_ticket_under_your_story_is_assigned_to_you() {
    let (out, fields) = made("me-1", &[], "Pin the version.", None);
    assert_eq!(fields["assignee"], json!({"accountId": "me-1"}));
    assert!(out.contains("assignee: you"), "{out}");
}

#[test]
fn a_ticket_under_someone_elses_story_has_no_assignee() {
    let (out, fields) = made("ann-2", &[], "Pin the version.", None);
    assert!(fields.get("assignee").is_none());
    assert!(
        out.contains("assignee: nobody (the story is not yours)"),
        "{out}"
    );
}

#[test]
fn a_sibling_label_is_kept_only_when_the_text_names_it() {
    let (out, fields) = made(
        "me-1",
        &["BE", "team-alpha"],
        "Pin the version in the BE of team-repo-orders.",
        None,
    );
    assert_eq!(fields["labels"], json!(["BE"]));
    assert!(out.contains("labels kept: BE"), "{out}");
    assert!(out.contains("labels left out: team-alpha"), "{out}");
}

#[test]
fn the_labels_the_caller_names_win_over_the_siblings() {
    let (_, fields) = made("me-1", &["BE", "team-alpha"], "Pin it.", Some("BE"));
    assert_eq!(fields["labels"], json!(["BE"]));
}

#[test]
fn a_ticket_made_already_is_not_made_again_and_another_parents_is_made() {
    let found = json!({"issues": [{"key": "PRJ-8",
        "fields": {"summary": "A task", "parent": {"key": "PRJ-100"}}}]});
    let (rest, sent) = rest("me-1", &[], found);
    let out = create(&rest, "Its text").make().unwrap();
    assert!(out.contains("Already there PRJ-8"), "{out}");
    assert!(sent.lock().unwrap().is_empty());
    let under_other = rest_for_other();
    let mut other = create(&under_other, "Its text");
    other.parent = Some("PRJ-7");
    let out = other.make().unwrap();
    assert!(out.contains("created PRJ-9"), "{out}");
}

fn rest_for_other() -> MockJiraRest {
    let mut rest = MockJiraRest::new();
    rest.expect_site().returning(|| "https://jira.test".into());
    rest.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/issue/createmeta/PRJ/issuetypes" => {
                json!({"issueTypes": [{"id": "10", "name": "Task"}]})
            }
            _ => json!({"fields": {}}),
        })
    });
    rest.expect_search()
        .withf(|asked| {
            asked["jql"]
                .as_str()
                .is_some_and(|jql| jql.contains("parent = PRJ-7") && jql.contains("currentUser()"))
        })
        .returning(|_| {
            Ok(json!({"issues": [{"key": "PRJ-8",
                "fields": {"summary": "A task", "parent": {"key": "PRJ-100"}}}]}))
        });
    rest.expect_post()
        .times(1)
        .returning(|_, _| Ok(json!({"key": "PRJ-9"})));
    rest
}

#[test]
fn a_dry_run_sends_nothing_and_a_related_ticket_is_linked() {
    let (rest, sent) = rest("me-1", &[], json!({"issues": []}));
    let mut dry = create(&rest, "Its text");
    dry.dry_run = true;
    dry.make().unwrap();
    assert!(sent.lock().unwrap().is_empty());
    let mut related = create(&rest, "Its text");
    related.relates = Some("PRJ-6");
    related.make().unwrap();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2, "the issue, then its link");
    assert_eq!(sent[1]["path"], "/rest/api/3/issueLink");
    assert_eq!(sent[1]["body"]["outwardIssue"]["key"], "PRJ-6");
}

#[test]
fn a_table_indented_under_a_numbered_step_is_a_table_inside_that_step() {
    let doc = markdown_to_adf("1. Check:\n   | a | b |\n   |---|---|\n   | 1 | 2 |\n2. Next");
    let list = &doc["content"][0];
    assert_eq!(list["type"], "orderedList");
    let step = &list["content"][0]["content"];
    assert_eq!(step[0]["type"], "paragraph");
    assert_eq!(step[1]["type"], "table");
    assert_eq!(step[1]["content"].as_array().map(Vec::len), Some(2));
    assert_eq!(list["content"][1]["content"][0]["type"], "paragraph");
}
