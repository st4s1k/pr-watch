//! The Jira guard the old app kept round a story that is not yours: a subtask of yours under a story someone else has
//! is never moved by PR Watch (the old `family.foreign()`). `prw` run as a program with the fake Jira logging every
//! write and the fake gh. Parity check of 2026-11-03 (dev/specs/rust-parity.md); a guard Rust lacks is an ignored test
//! that names the item which builds it.
use crate::common;

use common::ghworld::{node, open_prs};
use common::jiraworld::{base, check, issue, sandbox, start};
use serde_json::{json, Value};

fn story_of_ann() -> Value {
    let mut story = issue(
        "API-1",
        "The story",
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    );
    story["fields"]["assignee"] = json!({"accountId": "ann-id", "displayName": "Ann"});
    story
}

fn subtask_of_mine() -> Value {
    let mut sub = issue(
        "API-2",
        "Add the thing",
        "Sub-task",
        ("To Do", "new"),
        Some("active"),
    );
    sub["fields"]["parent"] = json!({"key": "API-1", "fields": {"summary": "The story"}});
    sub
}

#[test]
#[ignore = "gap, item rust-parity-jira-foreign-story: Rust moves a subtask of yours under a story someone else has"]
fn a_subtask_under_a_story_someone_else_has_is_never_moved() {
    let mut routes = base(&[story_of_ann(), subtask_of_mine()]);
    routes.extend([
        (
            "GET /rest/api/3/issue/API-2?fields=status,issuetype,project".into(),
            json!({"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Sub-task"}, "project": {"key": "api"}}})
            .to_string(),
        ),
        (
            "GET /rest/api/3/issue/API-2/transitions".into(),
            json!({"transitions": [{"id": "11", "name": "Start", "to": {"name": "In Progress",
                "statusCategory": {"key": "indeterminate"}}}]})
            .to_string(),
        ),
        (
            "POST /rest/api/3/issue/API-2/transitions".into(),
            String::new(),
        ),
    ]);
    let jira = start(&routes);
    let s = sandbox(
        &jira,
        json!({"start": {"status": "In Progress", "how": "auto"}, "pr": {"status": "In Progress", "how": "auto"},
            "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "auto"}}),
    );
    open_prs(
        &s,
        &[(167, node(167, "me", "API-2 Add the thing", json!({})))],
    );
    check(&s);
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
}
