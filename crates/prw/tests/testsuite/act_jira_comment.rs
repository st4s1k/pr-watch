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
        ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
        (
            "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created",
            r#"{"comments": [], "total": 0}"#,
        ),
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

fn comment_world(there: &str) -> (FakeJira, Sandbox, String) {
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
        (
            "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created",
            r#"{"comments": [], "total": 0}"#,
        ),
        (
            "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created",
            &json!({"comments": [
                {"id": "5", "author": {"accountId": "other-id"}, "body": body_of("A note")},
                {"id": "77", "author": {"accountId": "me-id"}, "body": body_of(there)}], "total": 2})
            .to_string(),
        ),
        ("POST /rest/api/3/issue/API-1/comment", r#"{"id": "77"}"#),
    ]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let file = s.home().join("note.md");
    std::fs::write(&file, "A note\n").unwrap();
    let path = file.to_str().unwrap().to_string();
    (jira, s, path)
}

fn body_of(text: &str) -> Value {
    json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

#[test]
fn a_comment_run_twice_is_posted_once_and_the_repeat_names_the_comment() {
    let (jira, s, path) = comment_world("A note");
    assert_eq!(s.prw(&["jira", "comment", "API-1", &path]).code, 0);
    let again = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.starts_with("Already there 77 "), "{}", again.out);
    assert_eq!(jira.writes().len(), 1, "the repeat posts nothing");
}

#[test]
fn a_comment_with_changed_text_is_posted() {
    let (jira, s, path) = comment_world("A note");
    assert_eq!(s.prw(&["jira", "comment", "API-1", &path]).code, 0);
    std::fs::write(&path, "A changed note\n").unwrap();
    assert_eq!(s.prw(&["jira", "comment", "API-1", &path]).code, 0);
    assert_eq!(jira.writes().len(), 2, "other words are a new comment");
}

const ANN: &str = r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#;

/// A fake Jira with no comment on API-1 yet, plus `routes` (the people Jira's user search answers), and a note file
/// holding `text`.
fn mention_world(text: &str, routes: &[(&str, &str)]) -> (FakeJira, Sandbox, String) {
    let mut all = vec![
        ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
        (
            "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created",
            r#"{"comments": [], "total": 0}"#,
        ),
        ("POST /rest/api/3/issue/API-1/comment", r#"{"id": "77"}"#),
        ("PUT /rest/api/3/issue/API-1/comment/77", r#"{"id": "77"}"#),
    ];
    all.extend_from_slice(routes);
    let jira = FakeJira::start(&all);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url}).to_string());
    s.jira_login();
    let file = s.home().join("note.md");
    std::fs::write(&file, text).unwrap();
    let path = file.to_str().unwrap().to_string();
    (jira, s, path)
}

/// The inline parts of the first paragraph of the one comment sent.
fn sent_parts(jira: &FakeJira) -> Vec<Value> {
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "one comment");
    let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
    sent["body"]["content"][0]["content"]
        .as_array()
        .unwrap()
        .clone()
}

fn mention(id: &str, text: &str) -> Value {
    json!({"type": "mention", "attrs": {"id": id, "text": text}})
}

#[test]
fn a_name_found_in_jira_goes_out_as_a_mention_part() {
    let (jira, s, path) = mention_world(
        "Ask @AnnLee today\n",
        &[("GET /rest/api/3/user/search?query=AnnLee", ANN)],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        sent_parts(&jira),
        vec![
            json!({"type": "text", "text": "Ask "}),
            mention("a-1", "@AnnLee"),
            json!({"type": "text", "text": " today"}),
        ]
    );
}

#[test]
fn a_name_close_but_not_exact_posts_nothing_and_names_the_nearest() {
    let (jira, s, path) = mention_world(
        "@Ann Lee\n",
        &[("GET /rest/api/3/user/search?query=Ann", ANN)],
    );
    for extra in [&[][..], &["--update", "77"][..]] {
        let mut words = vec!["jira", "comment", "API-1", path.as_str()];
        words.extend_from_slice(extra);
        let run = s.prw(&words);
        assert_eq!(run.code, 1, "{}", run.err);
        assert!(run.err.contains("'@Ann'"), "{}", run.err);
        assert!(run.err.contains("AnnLee"), "{}", run.err);
    }
    assert!(jira.writes().is_empty(), "no POST and no PUT");
}

#[test]
fn a_name_with_a_space_is_matched_whole_and_the_longer_name_wins() {
    let (jira, s, path) = mention_world(
        "@Dora Stone said yes\n",
        &[(
            "GET /rest/api/3/user/search?query=Dora",
            r#"[{"accountId":"d-1","displayName":"Dora","active":true},
                {"accountId":"d-2","displayName":"Dora Stone","active":true}]"#,
        )],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        sent_parts(&jira),
        vec![
            mention("d-2", "@Dora Stone"),
            json!({"type": "text", "text": " said yes"}),
        ]
    );
}

#[test]
fn a_name_nobody_has_posts_nothing_and_says_the_name() {
    let (jira, s, path) = mention_world(
        "Ask @Zed\n",
        &[("GET /rest/api/3/user/search?query=Zed", "[]")],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(run.err.contains("'@Zed'"), "{}", run.err);
    assert!(!run.err.contains("Nearest"), "{}", run.err);
    assert!(jira.writes().is_empty(), "no POST and no PUT");
}

#[test]
fn two_people_with_one_name_post_nothing_and_both_ids_are_named() {
    let (jira, s, path) = mention_world(
        "@Ann Lee\n",
        &[(
            "GET /rest/api/3/user/search?query=Ann",
            r#"[{"accountId":"a-1","displayName":"Ann Lee","active":true},
                {"accountId":"a-2","displayName":"Ann Lee","active":true}]"#,
        )],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(run.code, 1, "{}", run.err);
    for word in ["Ann Lee", "a-1", "a-2"] {
        assert!(run.err.contains(word), "{word}: {}", run.err);
    }
    assert!(jira.writes().is_empty(), "no POST and no PUT");
}

#[test]
fn an_at_in_code_or_in_an_email_is_left_alone_with_no_lookup() {
    let (jira, s, path) = mention_world(
        "Mail ann@acme.test and run `@Test`\n\n```java\n@Override\n```\n",
        &[],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        jira.seen()
            .iter()
            .all(|one| !one.path.contains("user/search")),
        "no lookup"
    );
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "one POST");
    assert!(writes[0].body.contains("ann@acme.test"));
    assert!(!writes[0].body.contains("\"mention\""));
}

#[test]
fn a_dry_run_shows_the_mention_part_and_writes_nothing() {
    let (jira, s, path) = mention_world(
        "Ask @AnnLee today\n",
        &[("GET /rest/api/3/user/search?query=AnnLee", ANN)],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path, "--dry-run"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains(r#""type": "mention""#), "{}", run.out);
    assert!(run.out.contains(r#""a-1""#), "{}", run.out);
    let shown: Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(shown["type"], "doc", "the bare document, as with no name");
    assert!(jira.writes().is_empty(), "a dry run writes nothing");
}

#[test]
fn a_comment_with_a_mention_run_twice_is_posted_once() {
    let mine = json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Ask "}, mention("a-1", "@AnnLee"), {"type": "text", "text": " today"}]}]});
    let listed = json!({"comments": [{"id": "77", "author": {"accountId": "me-id"}, "body": mine}], "total": 1})
        .to_string();
    let (jira, s, path) = mention_world(
        "Ask @AnnLee today\n",
        &[
            ("GET /rest/api/3/user/search?query=AnnLee", ANN),
            (
                "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created",
                &listed,
            ),
        ],
    );
    assert_eq!(s.prw(&["jira", "comment", "API-1", &path]).code, 0);
    let again = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.starts_with("Already there 77 "), "{}", again.out);
    assert_eq!(jira.writes().len(), 1, "the repeat posts nothing");
}

#[test]
fn two_names_in_one_line_both_go_out_and_a_closed_account_or_a_link_is_no_name() {
    let (jira, s, path) = mention_world(
        "@AnnLee and @Bo see [@docs](https://acme.test/docs) or mail @AnnLee@acme.test\n",
        &[
            ("GET /rest/api/3/user/search?query=AnnLee", ANN),
            (
                "GET /rest/api/3/user/search?query=Bo",
                r#"[{"accountId":"b-0","displayName":"Bo","active":false},
                    {"accountId":"b-1","displayName":"Bo","active":true}]"#,
            ),
        ],
    );
    let run = s.prw(&["jira", "comment", "API-1", &path]);
    assert_eq!(run.code, 0, "{}", run.err);
    let parts = sent_parts(&jira);
    assert_eq!(parts[0], mention("a-1", "@AnnLee"));
    assert_eq!(parts[1], json!({"type": "text", "text": " and "}));
    assert_eq!(parts[2], mention("b-1", "@Bo"), "the closed account is out");
    assert_eq!(parts[4]["text"], "@docs", "a link's label stays text");
    assert_eq!(parts[6], mention("a-1", "@AnnLee"));
    assert_eq!(
        parts[7],
        json!({"type": "text", "text": "@acme.test"}),
        "an @ straight after a name is no second name"
    );
}
