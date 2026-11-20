//! The Jira world the tickets' tests share: a sprint's issues, the routes every world has, a sandbox that reads them.
#![allow(dead_code)]
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

use super::PRW;

pub const SEARCH: &str = "POST /rest/api/3/search/jql";

pub fn issue(
    key: &str,
    title: &str,
    kind: &str,
    status: (&str, &str),
    sprint: Option<&str>,
) -> Value {
    let mut fields = json!({"summary": title, "status": {"name": status.0, "statusCategory": {"key": status.1}},
        "issuetype": {"name": kind, "subtask": kind == "Sub-task"}, "priority": {"name": "High"},
        "assignee": {"accountId": "me-id", "displayName": "Me"}, "customfield_10016": 3.0});
    if let Some(state) = sprint {
        fields["customfield_10020"] = json!([{"id": 42, "name": "Sprint 42", "state": state,
            "startDate": "2026-10-26T09:00:00.000Z", "endDate": "2026-11-09T09:00:00.000Z"}]);
    }
    json!({"key": key, "fields": fields})
}

pub fn page(issues: &[Value]) -> String {
    json!({"issues": issues, "isLast": true}).to_string()
}

/// The routes every world has: who you are, the field names, the project's statuses, and the sprint's three tickets.
pub fn base(mine: &[Value]) -> Vec<(String, String)> {
    vec![
        ("GET /rest/api/3/myself".into(), r#"{"accountId": "me-id", "displayName": "Me"}"#.into()),
        ("GET /rest/api/3/field".into(), r#"[{"id": "customfield_10020", "name": "Sprint"}, {"id": "customfield_10016", "name": "Story Points"}]"#.into()),
        ("GET /rest/api/3/project/PRJ/statuses".into(), r#"[{"statuses": [{"id": "1", "name": "To Do", "statusCategory": {"key": "new"}}, {"id": "2", "name": "In Progress", "statusCategory": {"key": "indeterminate"}}, {"id": "3", "name": "Pending", "statusCategory": {"key": "indeterminate"}}, {"id": "4", "name": "Ready to Test", "statusCategory": {"key": "indeterminate"}}, {"id": "5", "name": "Verified on Dev", "statusCategory": {"key": "indeterminate"}}, {"id": "6", "name": "Closed", "statusCategory": {"key": "done"}}, {"id": "9", "name": "Blocked", "statusCategory": {"key": "indeterminate"}}]}]"#.into()),
        (SEARCH.into(), page(mine)),
        (SEARCH.into(), page(&[])),
    ]
}

/// The board of sprint 42: its columns To Do | In Progress | Pending | Ready to Test | Verified on Dev | Closed, one
/// status each; "Blocked" is on no column.
pub fn board() -> Vec<(String, String)> {
    let columns: Vec<Value> = [
        ("To Do", "1"),
        ("In Progress", "2"),
        ("Pending", "3"),
        ("Ready to Test", "4"),
        ("Verified on Dev", "5"),
        ("Closed", "6"),
    ]
    .iter()
    .map(|(name, id)| json!({"name": name, "statuses": [{"id": id}]}))
    .collect();
    vec![
        (
            "GET /rest/agile/1.0/sprint/42".into(),
            r#"{"originBoardId": 7}"#.into(),
        ),
        (
            "GET /rest/agile/1.0/board/7/configuration".into(),
            json!({"columnConfig": {"columns": columns}}).to_string(),
        ),
    ]
}

pub fn start(routes: &[(String, String)]) -> FakeJira {
    let list: Vec<(&str, &str)> = routes
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    FakeJira::start(&list)
}

pub fn sandbox(jira: &FakeJira, moves: Value) -> Sandbox {
    sandbox_full(jira, moves, false)
}

/// The same with the top Fully automatic switch (`tickets.auto_full`) set to `full`.
pub fn sandbox_full(jira: &FakeJira, moves: Value, full: bool) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        &json!({"me": "me", "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"jira_moves": moves, "auto_full": full}})
        .to_string(),
    );
    s.jira_login();
    s
}

pub fn check(s: &Sandbox) -> Value {
    let run = s.prw(&["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}
