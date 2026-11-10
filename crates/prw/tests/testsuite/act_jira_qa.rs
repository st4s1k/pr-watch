//! The act of the QA note, on its own: `prw` run as a program with the fake Jira logging every request. One
//! `prw jira qa <KEY> <file>` edits the For QA part of the story's status comment in place (one PUT, the other parts
//! kept as they are, no second comment); `--dry-run` sends nothing; a story with no status comment gets nothing; and a
//! session's note on a key outside its ticket's family is refused by the guard before anything is sent.
use crate::common;

use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

fn paragraph(text: &str) -> Value {
    json!({"type": "paragraph", "content": [{"type": "text", "text": text}]})
}

fn heading(text: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": 4}, "content": [{"type": "text", "text": text}]})
}

fn comment(id: &str, nodes: &[Value]) -> Value {
    json!({"id": id, "body": {"type": "doc", "version": 1, "content": nodes}})
}

fn comments(list: &[Value]) -> String {
    json!({"comments": list, "total": list.len()}).to_string()
}

const LIST: &str = "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created";

#[test]
fn the_qa_note_edits_the_status_comments_for_qa_part_once_and_nothing_else() {
    let status = comment(
        "77",
        &[
            heading("Status"),
            paragraph("built"),
            heading("For QA"),
            paragraph("No: not yet"),
        ],
    );
    let chatter = comment("78", &[paragraph("a teammate's words")]);
    let jira = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/API-2?fields=parent",
            r#"{"fields": {"parent": {"key": "API-1"}}}"#,
        ),
        (LIST, &comments(&[chatter.clone(), status])),
        ("PUT /rest/api/3/issue/API-1/comment/77", r#"{"id": "77"}"#),
        (
            "GET /rest/api/3/issue/API-5?fields=parent",
            r#"{"fields": {}}"#,
        ),
        (
            "GET /rest/api/3/issue/API-5/comment?startAt=0&maxResults=100&orderBy=-created",
            &comments(&[chatter]),
        ),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let file = s.home().join("qa.md");
    std::fs::write(
        &file,
        "1. Open the orders page.\n2. Cancel an order; it says Cancelled.\n",
    )
    .unwrap();
    let path = file.to_str().unwrap();

    let dry = s.prw(&["jira", "qa", "API-2", path, "--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.err);
    assert!(jira.writes().is_empty(), "a dry run sends nothing");

    let done = s.prw(&["jira", "qa", "API-2", path]);
    assert_eq!(done.code, 0, "{}", done.err);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "one edit, no second comment");
    assert_eq!(writes[0].method, "PUT");
    assert_eq!(
        writes[0].path, "/rest/api/3/issue/API-1/comment/77",
        "the story's comment"
    );
    let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
    let content = sent["body"]["content"].as_array().unwrap();
    assert_eq!(
        content[0]["content"][0]["text"], "Status",
        "the parts before are kept"
    );
    assert_eq!(content[1]["content"][0]["text"], "built");
    assert_eq!(content[2]["content"][0]["text"], "For QA");
    assert_eq!(
        content[3]["type"], "orderedList",
        "the steps replace the old words"
    );
    assert_eq!(content.len(), 4);

    let none = s.prw(&["jira", "qa", "API-5", path]);
    assert_eq!(none.code, 1, "no status comment is refused: {}", none.err);
    assert!(none.err.contains("status comment"), "{}", none.err);
    assert_eq!(
        jira.writes().len(),
        1,
        "nothing written without a status comment"
    );

    let limits = json!({"kind": "build", "folders": [s.home()], "jira_keys": ["API-1", "API-2"]})
        .to_string();
    let ask = |command: &str| {
        let call =
            json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
        s.prw_with(&[], &call.to_string(), &["guard", &limits])
    };
    assert_eq!(ask("prw jira qa API-2 qa.md").code, 0);
    let other = ask("prw jira qa API-9 qa.md");
    assert_eq!(other.code, 2, "{}", other.err);
    assert!(other.err.contains("API-9"), "{}", other.err);
    assert_eq!(
        jira.writes().len(),
        1,
        "the refused note never reached Jira"
    );
}

#[test]
fn the_qa_note_names_a_person_with_a_mention_and_a_wrong_name_edits_nothing() {
    let status = comment("77", &[heading("Status"), paragraph("built")]);
    let jira = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/API-2?fields=parent",
            r#"{"fields": {"parent": {"key": "API-1"}}}"#,
        ),
        (LIST, &comments(&[status])),
        ("PUT /rest/api/3/issue/API-1/comment/77", r#"{"id": "77"}"#),
        (
            "GET /rest/api/3/user/search?query=AnnLee",
            r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#,
        ),
        (
            "GET /rest/api/3/user/search?query=Ann",
            r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#,
        ),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let file = s.home().join("qa.md");
    let path = file.to_str().unwrap();

    std::fs::write(&file, "1. Ask @Ann Lee.\n").unwrap();
    let wrong = s.prw(&["jira", "qa", "API-2", path]);
    assert_eq!(wrong.code, 1, "{}", wrong.err);
    assert!(wrong.err.contains("AnnLee"), "{}", wrong.err);
    assert!(jira.writes().is_empty(), "a wrong name edits nothing");

    std::fs::write(&file, "1. Ask @AnnLee for the test user.\n").unwrap();
    let done = s.prw(&["jira", "qa", "API-2", path]);
    assert_eq!(done.code, 0, "{}", done.err);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "one PUT");
    let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
    let item = &sent["body"]["content"][3]["content"][0]["content"][0]["content"];
    assert_eq!(
        item[1],
        json!({"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}}),
        "{sent}"
    );
}
