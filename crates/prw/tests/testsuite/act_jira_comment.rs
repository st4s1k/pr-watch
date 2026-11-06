//! The act of a Jira comment, on its own: `prw` run as a program with the fake Jira logging every request. One
//! `prw jira comment` sends one comment (one POST, the document in Atlassian format); `--update` edits that comment
//! and sends no second; `--dry-run` sends nothing; and a session's comment on a key outside its ticket's family is
//! refused by the guard before anything is sent.
use crate::common;

use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

#[test]
fn a_comment_is_sent_once_edited_in_place_and_never_by_a_dry_run_or_outside_the_family() {
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/issue/API-1/comment", r#"{"id": "77"}"#),
        ("PUT /rest/api/3/issue/API-1/comment/77", r#"{"id": "77"}"#),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let file = s.home().join("note.md");
    std::fs::write(&file, "#### Status\n\n- one point\n").unwrap();
    let path = file.to_str().unwrap();

    assert_eq!(
        s.prw(&["jira", "comment", "API-1", path, "--dry-run"]).code,
        0
    );
    assert!(
        jira.seen().is_empty(),
        "a dry run sends nothing and asks nothing"
    );

    assert_eq!(s.prw(&["jira", "comment", "API-1", path]).code, 0);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "one comment, one POST");
    assert_eq!(writes[0].method, "POST");
    let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
    assert_eq!(sent["body"]["type"], "doc");
    assert_eq!(sent["body"]["content"][0]["type"], "heading");

    assert_eq!(
        s.prw(&["jira", "comment", "API-1", path, "--update", "77"])
            .code,
        0
    );
    let writes = jira.writes();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        writes.iter().filter(|one| one.method == "POST").count(),
        1,
        "the update sends no second post"
    );
    assert_eq!(writes[1].path, "/rest/api/3/issue/API-1/comment/77");

    // a plan session on API-1 may comment there, and the guard refuses API-9 before anything is sent
    let limits = json!({"kind": "plan", "folders": [s.home()], "jira_keys": ["API-1"]}).to_string();
    let ask = |command: &str| {
        let call =
            json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
        s.prw_with(&[], &call.to_string(), &["guard", &limits])
    };
    assert_eq!(ask("prw jira comment API-1 note.md").code, 0);
    let other = ask("prw jira comment API-9 note.md");
    assert_eq!(other.code, 2, "{}", other.err);
    assert!(other.err.contains("API-9"), "{}", other.err);
    assert_eq!(
        jira.writes().len(),
        2,
        "the refused comment never reached Jira"
    );
}
