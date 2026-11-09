//! `prw jira create` twice with the same summary under the same parent makes one issue: it searches for yours of
//! the last 10 minutes first, and says "Already there" with that key. Another parent is another issue.
use crate::common;

use common::PRW;
use serde_json::json;
use testkit::{FakeJira, Sandbox};

fn world(found: &str) -> (FakeJira, Sandbox, String) {
    let jira = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/createmeta/api/issuetypes",
            r#"{"issueTypes": [{"id": "10", "name": "Task"}]}"#,
        ),
        (
            "GET /rest/api/3/issue/createmeta/api/issuetypes/10?maxResults=200",
            r#"{"fields": []}"#,
        ),
        ("GET /rest/api/3/issue/API-5", r#"{"fields": {}}"#),
        ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
        ("POST /rest/api/3/search/jql", found),
        ("POST /rest/api/3/issue", r#"{"key": "API-9"}"#),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let body = s.home().join("body.md");
    std::fs::write(&body, "# A task\n\nIts text\n").unwrap();
    let path = body.to_str().unwrap().to_string();
    (jira, s, path)
}

fn create(s: &Sandbox, path: &str, parent: &str) -> testkit::Run {
    s.prw(&[
        "jira",
        "create",
        path,
        "--project",
        "api",
        "--type",
        "Task",
        "--like",
        "API-5",
        "--parent",
        parent,
    ])
}

#[test]
fn a_ticket_created_twice_with_the_same_summary_is_created_once() {
    let found = json!({"issues": [{"key": "API-9", "fields": {"summary": "A task", "parent": {"key": "API-7"}}}]});
    let (jira, s, path) = world(&found.to_string());
    assert_eq!(create(&s, &path, "API-7").code, 0);
    let again = create(&s, &path, "API-7");
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.contains("Already there API-9"), "{}", again.out);
    assert_eq!(jira.writes().len(), 1, "the repeat creates nothing");
    let asked = jira
        .seen()
        .into_iter()
        .find(|one| one.path.ends_with("/search/jql"))
        .unwrap();
    assert!(
        asked.body.contains("parent = API-7") && asked.body.contains("currentUser()"),
        "{}",
        asked.body
    );
}

#[test]
fn the_same_summary_under_another_parent_is_created() {
    let found = json!({"issues": [{"key": "API-9", "fields": {"summary": "A task", "parent": {"key": "API-7"}}}]});
    let (jira, s, path) = world(&found.to_string());
    assert_eq!(create(&s, &path, "API-7").code, 0);
    let other = create(&s, &path, "API-8");
    assert_eq!(other.code, 0, "{}", other.err);
    assert!(other.out.contains("created API-9"), "{}", other.out);
    assert_eq!(jira.writes().len(), 2);
}
