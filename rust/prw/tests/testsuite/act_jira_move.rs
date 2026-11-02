//! The act of a Jira move by hand, on its own: `prw jira transition <KEY> <id>` sends that one transition and nothing
//! else; listing the moves sends none; and a session may move only its ticket's family. The moves PR Watch makes by
//! itself (By itself, Ask me, no path, a failed call) are tests/tickets_jira.rs's, each with the fake Jira logging
//! every write.
use crate::common;

use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

#[test]
fn a_transition_sends_that_one_move_and_listing_sends_none() {
    let jira = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/API-1?fields=status",
            r#"{"fields": {"status": {"name": "In Progress"}}}"#,
        ),
        (
            "GET /rest/api/3/issue/API-1/transitions",
            r#"{"transitions": [{"id": "31", "name": "Done", "to": {"name": "Done"}}]}"#,
        ),
        ("POST /rest/api/3/issue/API-1/transitions", ""),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    assert_eq!(s.prw(&["jira", "transition", "API-1"]).code, 0);
    assert!(jira.writes().is_empty(), "listing the moves sends none");
    assert_eq!(s.prw(&["jira", "transition", "API-1", "31"]).code, 0);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "that one transition and nothing else");
    assert_eq!(
        serde_json::from_str::<Value>(&writes[0].body).unwrap(),
        json!({"transition": {"id": "31"}})
    );

    // the guard: a move with an id only on the session's family; listing any ticket is a read
    let limits =
        json!({"kind": "build", "folders": [s.home()], "jira_keys": ["API-1"]}).to_string();
    let ask = |command: &str| {
        let call =
            json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
        s.prw_with(&[], &call.to_string(), &["guard", &limits])
    };
    assert_eq!(ask("prw jira transition API-1 31").code, 0);
    assert_eq!(
        ask("prw jira transition API-9").code,
        0,
        "listing is a read"
    );
    assert_eq!(ask("prw jira transition API-9 31").code, 2);
}
