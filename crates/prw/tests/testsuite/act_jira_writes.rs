//! The acts of a new issue and a description change, on their own: `prw jira create` and `prw jira description put`
//! each send one write, none with `--dry-run`, and none from any session: the guard refuses them to every kind.
use crate::common;

use common::PRW;
use serde_json::json;
use testkit::{FakeJira, Sandbox};

const KINDS: [&str; 7] = [
    "review", "fix", "conflict", "check", "plan", "build", "chat",
];

#[test]
fn create_and_description_put_each_send_one_write_and_none_from_any_session() {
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
        ("POST /rest/api/3/issue", r#"{"key": "API-9"}"#),
        ("PUT /rest/api/3/issue/API-1", ""),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let body = s.home().join("body.md");
    std::fs::write(&body, "# A task\n\nIts text\n").unwrap();
    let doc = s.home().join("d.json");
    std::fs::write(
        &doc,
        json!({"type": "doc", "version": 1, "content": []}).to_string(),
    )
    .unwrap();
    let create = [
        "jira",
        "create",
        body.to_str().unwrap(),
        "--project",
        "api",
        "--type",
        "Task",
        "--like",
        "API-5",
    ];
    let put = ["jira", "description", "API-1", "put", doc.to_str().unwrap()];

    for words in [&create[..], &put[..]] {
        let mut dry = words.to_vec();
        dry.push("--dry-run");
        assert_eq!(s.prw(&dry).code, 0);
    }
    assert!(jira.writes().is_empty(), "a dry run sends no write");

    assert_eq!(s.prw(&create).code, 0);
    assert_eq!(jira.writes().len(), 1, "create is one write");
    assert_eq!(s.prw(&put).code, 0);
    let writes = jira.writes();
    assert_eq!(writes.len(), 2, "description put is one write");
    assert_eq!(
        (writes[0].method.as_str(), writes[1].method.as_str()),
        ("POST", "PUT")
    );

    // no session of any kind may run either
    for kind in KINDS {
        let limits = json!({"kind": kind, "folders": [s.home()], "jira_keys": ["API-1", "API-5"]})
            .to_string();
        for command in [
            "prw jira create body.md --project api --type Task --like API-5",
            "prw jira description API-1 put d.json",
            "prw jira sync API-1 orders",
            "prw jira changes --mark API-1",
            "prw jira login",
        ] {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
            let run = s.prw_with(&[], &call.to_string(), &["guard", &limits]);
            assert_eq!(run.code, 2, "{kind}: {command}: {}", run.err);
        }
    }
    assert_eq!(jira.writes().len(), 2, "no session reached Jira");
}
