//! The jira-ticket skill's words as `prw jira ...`, run as a program against the fake Jira and the fake gh: fetch, root,
//! sync (ours and an outside team's), text, render, description get and put, transition, changes, attachments, comment
//! (the State column read from GitHub, update, reply, dry run, the kept (key, id) row), create, and login. With no
//! login each says to run `prw jira login`.
use crate::common;

use common::ghworld::answer;
use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

fn export(
    key: &str,
    kind: &str,
    status: &str,
    parent: &str,
    subtasks: &[&str],
    extra: &str,
) -> String {
    let parent = if parent.is_empty() {
        String::new()
    } else {
        format!("<parent id=\"9\">{parent}</parent>")
    };
    let subs: String = subtasks
        .iter()
        .map(|k| format!("<subtask id=\"1\">{k}</subtask>"))
        .collect();
    format!(
        "<rss><channel><item><title>[{key}] Title of {key}</title><key id=\"1\">{key}</key><summary>Title of {key}</summary>\
         <type id=\"5\">{kind}</type><status id=\"1\">{status}</status>{parent}<subtasks>{subs}</subtasks>\
         <description>&lt;p&gt;Text of {key}&lt;/p&gt;</description>{extra}\
         <comments><comment id=\"7\" author=\"ann\" created=\"Tue, 27 Oct 2026\">&lt;p&gt;A comment&lt;/p&gt;</comment></comments>\
         </item></channel></rss>"
    )
}

fn xml_route(key: &str) -> String {
    format!("GET /si/jira.issueviews:issue-xml/{key}/{key}.xml")
}

fn sandbox(jira: &FakeJira) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        &json!({"me": "me", "jira_site": jira.url, "jira_team": "Mine", "tickets_dir": s.home().join("tickets"),
            "repos": [{"repo": "acme/orders", "name": "orders"}]})
        .to_string(),
    );
    s.jira_login();
    s
}

fn story_world() -> Vec<(String, String)> {
    let epic = export("API-100", "Epic", "Open", "", &[], "<customfield><customfieldname>Team</customfieldname><customfieldvalues>Other</customfieldvalues></customfield>");
    vec![
        (xml_route("API-100"), epic),
        (
            xml_route("API-1"),
            export(
                "API-1",
                "Story",
                "In Progress",
                "API-100",
                &["API-2", "API-3"],
                "",
            ),
        ),
        (
            xml_route("API-2"),
            export("API-2", "Sub-task", "To Do", "API-1", &[], ""),
        ),
        (
            xml_route("API-3"),
            export("API-3", "Sub-task", "Done", "API-1", &[], ""),
        ),
    ]
}

fn start(routes: &[(String, String)]) -> FakeJira {
    let list: Vec<(&str, &str)> = routes
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    FakeJira::start(&list)
}

#[test]
fn each_word_with_no_login_says_to_run_prw_jira_login() {
    let jira = FakeJira::start(&[]);
    let s = Sandbox::new(PRW);
    s.config(&json!({"jira_site": jira.url, "tickets_dir": "/tmp/none"}).to_string());
    for words in [
        vec!["jira", "fetch", "API-1"],
        vec!["jira", "root", "API-1"],
        vec!["jira", "sync", "API-1", "orders"],
        vec!["jira", "text", "API-1"],
        vec!["jira", "transition", "API-1"],
        vec!["jira", "attachments", "API-1", "/tmp/none"],
    ] {
        let run = s.prw(&words);
        assert_eq!(run.code, 1, "{words:?}: {}", run.err);
        assert!(run.err.contains("prw jira login"), "{words:?}: {}", run.err);
    }
    assert!(jira.seen().is_empty(), "nothing was asked of Jira");
}

#[test]
fn login_saves_the_email_and_token_where_only_you_can_read_them() {
    let s = Sandbox::new(PRW);
    let run = s.prw_with(&[], "me@example.test\nsecret-token\n", &["jira", "login"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let file = s.home().join(".config/jira/credentials");
    let text = std::fs::read_to_string(&file).expect("the credentials");
    assert!(
        text.contains("JIRA_EMAIL=me@example.test") && text.contains("JIRA_TOKEN=secret-token")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    assert!(!std::fs::read_to_string(s.state().join("config.json"))
        .unwrap()
        .contains("secret-token"));
}

#[test]
fn fetch_root_sync_text_and_render_read_the_ticket() {
    let jira = start(&story_world());
    let s = sandbox(&jira);
    let file = s.home().join("one.xml");
    assert_eq!(
        s.prw(&["jira", "fetch", "API-2", file.to_str().unwrap()])
            .code,
        0
    );
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("<key id=\"1\">API-2</key>"));
    // a sub-task's root is its story; a story's is itself (its epic is no work root)
    let roots = s.prw(&["jira", "root", "API-2", "API-1"]).out;
    let lines: Vec<&str> = roots.lines().collect();
    assert!(
        lines[0].contains("API-2") && lines[0].contains("-> API-1"),
        "{roots}"
    );
    assert!(
        lines[1].contains("API-1") && lines[1].contains("-> API-1"),
        "{roots}"
    );
    // sync files the story and its subtasks under <service>/<EPIC>/<ROOT>/
    let said = s.prw(&["jira", "sync", "API-2", "orders"]);
    assert_eq!(said.code, 0, "{}", said.err);
    let dir = s.home().join("tickets/orders/API-100/API-1");
    for key in ["API-1", "API-2", "API-3"] {
        assert!(
            dir.join(format!("{key}.xml")).is_file(),
            "{key} is filed: {}",
            said.out
        );
    }
    assert!(s
        .home()
        .join("tickets/orders/API-100/API-100.xml")
        .is_file());
    // render prints an export as plain text
    let shown = s
        .prw(&[
            "jira",
            "render",
            dir.join("API-1.xml").to_str().unwrap(),
            "--comments",
        ])
        .out;
    assert!(
        shown.contains("Story")
            && shown.contains("subtasks: API-2, API-3")
            && shown.contains("Text of API-1"),
        "{shown}"
    );
    assert!(
        shown.contains("COMMENTS (1)") && shown.contains("A comment"),
        "{shown}"
    );
    // an outside team's service goes under _external/ (on a fresh tickets folder: a folder that exists is reused)
    std::fs::remove_dir_all(s.home().join("tickets")).unwrap();
    assert_eq!(s.prw(&["jira", "sync", "API-2", "billing"]).code, 0);
    assert!(s
        .home()
        .join("tickets/_external/billing/API-100/API-1/API-2.xml")
        .is_file());
    assert!(jira.writes().is_empty());
}

#[test]
fn text_prints_the_description_and_comments() {
    let issue = json!({"key": "API-1", "fields": {"summary": "A story", "status": {"name": "To Do"},
        "description": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Plain words"}]}]},
        "comment": {"total": 2, "comments": [{"id": "7", "author": {"displayName": "Ann"}, "created": "2026-10-27",
            "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hello"}]}]}},
            {"id": "8", "parentId": "7", "author": {"displayName": "Bob"}, "created": "2026-10-28",
            "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hi back"}]}]}}]}}})
    .to_string();
    let jira = FakeJira::start(&[(
        "GET /rest/api/3/issue/API-1?fields=summary,description,comment,status",
        &issue,
    )]);
    let s = sandbox(&jira);
    let out = s.prw(&["jira", "text", "API-1"]).out;
    assert!(
        out.contains("===== API-1 | To Do | A story") && out.contains("Plain words"),
        "{out}"
    );
    assert!(
        out.contains("comments: 2") && out.contains("by Ann") && out.contains("Hello"),
        "{out}"
    );
    let line = |id: &str| {
        out.lines()
            .find(|l| l.starts_with(&format!("--- comment {id} ")))
            .unwrap_or("")
    };
    assert!(line("8").contains("reply to 7"), "{out}");
    assert!(!line("7").contains("reply to"), "{out}");
}

#[test]
fn description_get_then_put_round_trips_and_a_dry_run_sends_nothing() {
    let doc =
        json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": []}]})
            .to_string();
    let issue = json!({"fields": {"description": serde_json::from_str::<Value>(&doc).unwrap()}})
        .to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/issue/API-1?fields=description", &issue),
        ("PUT /rest/api/3/issue/API-1", ""),
    ]);
    let s = sandbox(&jira);
    let file = s.home().join("d.json");
    assert_eq!(
        s.prw(&[
            "jira",
            "description",
            "API-1",
            "get",
            file.to_str().unwrap()
        ])
        .code,
        0
    );
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["type"], "doc");
    assert_eq!(
        s.prw(&[
            "jira",
            "description",
            "API-1",
            "put",
            file.to_str().unwrap(),
            "--dry-run"
        ])
        .code,
        0
    );
    assert!(jira.writes().is_empty(), "a dry run sends nothing");
    assert_eq!(
        s.prw(&[
            "jira",
            "description",
            "API-1",
            "put",
            file.to_str().unwrap()
        ])
        .code,
        0
    );
    let writes = jira.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].method, "PUT");
    let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
    assert_eq!(sent["fields"]["description"], saved);
}

#[test]
fn transition_lists_the_moves_and_applies_one() {
    let jira = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/API-1?fields=status",
            r#"{"fields": {"status": {"name": "To Do"}}}"#,
        ),
        (
            "GET /rest/api/3/issue/API-1/transitions",
            r#"{"transitions": [{"id": "31", "name": "Start", "to": {"name": "In Progress"}}]}"#,
        ),
        ("POST /rest/api/3/issue/API-1/transitions", ""),
    ]);
    let s = sandbox(&jira);
    let listed = s.prw(&["jira", "transition", "API-1"]).out;
    assert!(
        listed.contains("API-1 status: To Do") && listed.contains("31: Start -> In Progress"),
        "{listed}"
    );
    assert!(jira.writes().is_empty());
    assert_eq!(s.prw(&["jira", "transition", "API-1", "31"]).code, 0);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(
        serde_json::from_str::<Value>(&writes[0].body).unwrap(),
        json!({"transition": {"id": "31"}})
    );
}

#[test]
fn changes_names_what_moved_since_mark_and_attachments_saves_the_files() {
    let found = |updated: &str| {
        json!({"issues": [{"key": "API-1", "fields": {"updated": updated, "summary": "A story", "status": {"name": "In Progress"}}}]}).to_string()
    };
    let search = "GET /rest/api/3/search/jql?jql=key%20in%20(API-1)&fields=updated,summary,status&maxResults=1";
    let (first, second) = (
        found("2026-10-28T10:00:00.000+0000"),
        found("2026-10-29T10:00:00.000+0000"),
    );
    let log = json!({"values": [{"created": "2026-10-29T09:00:00.000+0000", "author": {"displayName": "Ann"},
        "items": [{"field": "status", "fromString": "To Do", "toString": "In Progress"},
                  {"field": "description", "fromString": "old line", "toString": "new line"}]}], "isLast": true}).to_string();
    let attached = json!({"fields": {"attachment": [
        {"id": "5", "filename": "shot one.png", "size": 3, "created": "2026-10-28", "author": {"displayName": "Ann"}}]}}).to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/myself", r#"{"accountId": "me"}"#),
        (search, &first),
        (search, &second),
        (
            "GET /rest/api/3/issue/API-1/changelog?startAt=0&maxResults=100",
            &log,
        ),
        (
            "GET /rest/api/3/issue/API-1/comment?orderBy=-created&maxResults=50",
            r#"{"comments": []}"#,
        ),
        ("GET /rest/api/3/issue/API-1?fields=attachment", &attached),
        ("GET /rest/api/3/attachment/content/5", "abc"),
    ]);
    let s = sandbox(&jira);
    let run = s.prw(&["jira", "changes", "--mark", "API-1"]);
    let marked = run.out;
    assert!(
        marked.contains("CHANGED since ever (no baseline)"),
        "{marked} {} {:?}",
        run.err,
        jira.seen()
    );
    let tickets = s.home().join("tickets");
    assert!(std::fs::read_to_string(tickets.join(".jira-seen.json"))
        .unwrap()
        .contains("2026-10-28"));
    let later = s.prw(&["jira", "changes", "API-1"]).out;
    assert!(
        later.contains("CHANGED since 2026-10-28 10:00Z (last --mark)"),
        "{later}"
    );
    assert!(
        later.contains("status: To Do -> In Progress")
            && later.contains("-old line")
            && later.contains("+new line"),
        "{later}"
    );
    let out = s.home().join("files");
    let said = s
        .prw(&["jira", "attachments", "API-1", out.to_str().unwrap()])
        .out;
    assert!(
        said.contains("shot_one.png") && said.contains("Ann"),
        "{said}"
    );
    assert_eq!(std::fs::read(out.join("shot_one.png")).unwrap(), b"abc");
}

fn world_of_prs(s: &Sandbox) {
    let pr = |number: &str, repo: &str, state: &str, sha: &str| {
        let body = if sha.is_empty() {
            json!({"state": state})
        } else {
            json!({"state": state, "mergeCommit": {"oid": sha}})
        };
        answer(
            &[
                "pr",
                "view",
                number,
                "--repo",
                repo,
                "--json",
                "state,mergeCommit",
            ],
            &[],
            body.to_string(),
        )
    };
    s.world(
        &json!({"answers": [
            pr("369", "acme/platform", "MERGED", "abcdef1234567"),
            pr("167", "acme/orders", "MERGED", "9999999aaaa"),
            pr("12", "acme/orders", "CLOSED", ""),
        ]})
        .to_string(),
    );
}

const STATUS: &str = "#### Status\n\nIt does **a thing**, see [the page](https://example.test/x) and https://example.test/y.\n\n- first point\n- second `code`\n\n1. one\n2. two\n\n```sh\nls -l\n```\n\n| Subtask | What | Pull request | State |\n|---|---|---|---|\n| API-2 | platform | [platform #369](https://github.com/acme/platform/pull/369) | Open |\n| API-3 | orders | [orders #167](https://github.com/acme/orders/pull/167) | Open |\n| API-4 | tried | [orders #12](https://github.com/acme/orders/pull/12) | Open |\n";

fn texts(node: &Value, out: &mut Vec<String>) {
    if let Some(text) = node["text"].as_str() {
        out.push(text.to_string());
    }
    for child in node["content"].as_array().into_iter().flatten() {
        texts(child, out);
    }
}

#[test]
fn comment_posts_a_markdown_file_as_adf_with_the_state_column_read_from_github() {
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
        (
            "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created",
            r#"{"comments": [], "total": 0}"#,
        ),
        ("POST /rest/api/3/issue/API-1/comment", r#"{"id": "77"}"#),
        ("PUT /rest/api/3/issue/API-1/comment/77", r#"{"id": "77"}"#),
        (
            "GET /rest/api/3/issue/API-1/comment/77",
            r#"{"id": "77", "parentId": "70"}"#,
        ),
        (
            "POST /rest/api/3/issue/API-1/comment",
            r#"{"id": "78", "parentId": "70"}"#,
        ),
    ]);
    let s = sandbox(&jira);
    world_of_prs(&s);
    let file = s.home().join("status.md");
    std::fs::write(&file, STATUS).unwrap();
    let path = file.to_str().unwrap();
    // a dry run prints the document and posts nothing
    let dry = s.prw(&["jira", "comment", "API-1", path, "--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.err);
    assert_eq!(
        serde_json::from_str::<Value>(&dry.out).unwrap()["type"],
        "doc"
    );
    assert!(jira.seen().is_empty(), "a dry run asks Jira nothing");
    // a post: the document in Atlassian format, every State cell from GitHub
    let posted = s.prw(&["jira", "comment", "API-1", path]);
    assert_eq!(posted.code, 0, "{}", posted.err);
    assert!(
        posted.out.contains("77") && posted.out.contains("focusedCommentId=77"),
        "{}",
        posted.out
    );
    let writes = jira.writes();
    assert_eq!(writes.len(), 1);
    let doc = serde_json::from_str::<Value>(&writes[0].body).unwrap()["body"].clone();
    let kinds: Vec<&str> = doc["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|b| b["type"].as_str())
        .collect();
    assert_eq!(
        kinds,
        [
            "heading",
            "paragraph",
            "bulletList",
            "orderedList",
            "codeBlock",
            "table"
        ]
    );
    let mut words = Vec::new();
    texts(&doc["content"][5], &mut words);
    let table = words.join("|");
    assert!(
        table.contains("abcdef1") && table.contains("9999999"),
        "every row is read again: {table}"
    );
    assert!(
        table.contains("Closed") && !table.contains("Open"),
        "{table}"
    );
    // an update edits that comment and sends no second post
    assert_eq!(
        s.prw(&["jira", "comment", "API-1", path, "--update", "77"])
            .code,
        0
    );
    let writes = jira.writes();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        (writes[1].method.as_str(), writes[1].path.as_str()),
        ("PUT", "/rest/api/3/issue/API-1/comment/77")
    );
    // a reply threads under the first comment of the target's thread
    assert_eq!(
        s.prw(&["jira", "comment", "API-1", path, "--reply-to", "77"])
            .code,
        0
    );
    let last = jira.writes().pop().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&last.body).unwrap()["parentId"],
        70
    );
    // each comment posted or edited is kept as a (key, id) row
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let kept: i64 = db
        .query_row(
            "SELECT count(*) FROM serve WHERE name = 'note:jira-own:API-1 77'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1, "the posted comment is kept as a (key, id) row");
}

#[test]
fn create_copies_the_siblings_fields_but_none_of_its_planning() {
    let types = json!({"issueTypes": [{"id": "10", "name": "Task"}]}).to_string();
    let meta = json!({"fields": [
        {"fieldId": "labels", "name": "Labels", "schema": {"type": "array", "items": "string"}},
        {"fieldId": "customfield_1", "name": "Team", "schema": {"type": "team", "custom": "x:atlassian-team"}},
        {"fieldId": "customfield_2", "name": "Sprint", "schema": {"type": "array", "items": "json"}},
        {"fieldId": "assignee", "name": "Assignee", "schema": {"type": "user"}},
    ]}).to_string();
    let like = json!({"fields": {"labels": ["backend"], "customfield_1": {"id": "team-9", "name": "Mine"},
        "customfield_2": [{"id": 4}], "assignee": {"accountId": "x"}, "parent": {"key": "API-100"}}}).to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/issue/createmeta/api/issuetypes", &types),
        (
            "GET /rest/api/3/issue/createmeta/api/issuetypes/10?maxResults=200",
            &meta,
        ),
        ("GET /rest/api/3/issue/API-5", &like),
        ("POST /rest/api/3/issue", r#"{"key": "API-9"}"#),
        ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
        ("POST /rest/api/3/issueLink", ""),
    ]);
    let s = sandbox(&jira);
    let body = s.home().join("body.md");
    std::fs::write(
        &body,
        "# A new task\n\nIts first line\nstill the first paragraph.\n",
    )
    .unwrap();
    let args = [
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
    let mut dry = args.to_vec();
    dry.push("--dry-run");
    assert_eq!(s.prw(&dry).code, 0);
    assert!(jira.writes().is_empty(), "a dry run sends nothing");
    let mut more = args.to_vec();
    more.extend(["--relates", "API-6"]);
    let made = s.prw(&more);
    assert_eq!(made.code, 0, "{}", made.err);
    assert!(made.out.contains("created API-9"), "{}", made.out);
    let writes = jira.writes();
    assert_eq!(writes.len(), 2, "the issue, then its link");
    let fields = serde_json::from_str::<Value>(&writes[0].body).unwrap()["fields"].clone();
    assert_eq!(fields["summary"], "A new task");
    assert!(
        fields.get("labels").is_none(),
        "a label the text does not name is not copied"
    );
    assert_eq!(fields["customfield_1"], "team-9");
    assert_eq!(fields["parent"], json!({"key": "API-100"}));
    assert!(
        fields.get("customfield_2").is_none() && fields.get("assignee").is_none(),
        "no sprint, no assignee"
    );
}

/// A create under a story: `parent_assignee` is the story's assignee account, the user being "me-1".
fn create_under_a_story(
    parent_assignee: &str,
    sibling_labels: &[&str],
    body_text: &str,
    extra: &[&str],
) -> (String, Value) {
    let types = json!({"issueTypes": [{"id": "10", "name": "Task"}]}).to_string();
    let meta = json!({"fields": [
        {"fieldId": "labels", "name": "Labels", "schema": {"type": "array", "items": "string"}},
    ]})
    .to_string();
    let like =
        json!({"fields": {"labels": sibling_labels, "parent": {"key": "API-100"}}}).to_string();
    let story = json!({"fields": {"assignee": {"accountId": parent_assignee}}}).to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/issue/createmeta/api/issuetypes", &types),
        (
            "GET /rest/api/3/issue/createmeta/api/issuetypes/10?maxResults=200",
            &meta,
        ),
        ("GET /rest/api/3/issue/API-5", &like),
        ("GET /rest/api/3/issue/API-100?fields=assignee", &story),
        ("GET /rest/api/3/myself", r#"{"accountId": "me-1"}"#),
        ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
        ("POST /rest/api/3/issue", r#"{"key": "API-9"}"#),
    ]);
    let s = sandbox(&jira);
    let body = s.home().join("body.md");
    std::fs::write(&body, format!("# A new task\n\n{body_text}\n")).unwrap();
    let mut args = vec![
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
    args.extend(extra);
    let made = s.prw(&args);
    assert_eq!(made.code, 0, "{}", made.err);
    let writes = jira.writes();
    assert_eq!(writes.len(), 1);
    (
        made.out,
        serde_json::from_str::<Value>(&writes[0].body).unwrap()["fields"].clone(),
    )
}

#[test]
fn create_under_the_users_story_assigns_the_user_and_says_so() {
    let (out, fields) = create_under_a_story("me-1", &[], "Pin the version.", &[]);
    assert_eq!(fields["assignee"], json!({"accountId": "me-1"}));
    assert!(out.contains("assignee: you"), "{out}");
}

#[test]
fn create_under_someone_elses_story_leaves_the_assignee_empty_and_says_so() {
    let (out, fields) = create_under_a_story("ann-2", &[], "Pin the version.", &[]);
    assert!(fields.get("assignee").is_none());
    assert!(
        out.contains("assignee: nobody (the story is not yours)"),
        "{out}"
    );
}

#[test]
fn create_keeps_a_sibling_label_only_when_the_text_names_it_and_lists_the_rest() {
    let (out, fields) = create_under_a_story(
        "me-1",
        &["BE", "Harbor"],
        "Pin the version in the BE of team-repo-orders.",
        &[],
    );
    assert_eq!(fields["labels"], json!(["BE"]));
    assert!(out.contains("labels kept: BE"), "{out}");
    assert!(out.contains("labels left out: Harbor"), "{out}");
}

#[test]
fn create_takes_the_labels_the_caller_names_over_the_siblings() {
    let (_, fields) =
        create_under_a_story("me-1", &["BE", "Harbor"], "Pin it.", &["--labels", "BE"]);
    assert_eq!(fields["labels"], json!(["BE"]));
}

fn team_field(team: &str) -> String {
    format!("<customfield><customfieldname>Team</customfieldname><customfieldvalues>{team}</customfieldvalues></customfield>")
}

/// A story under an epic, with the given Teams, and a sandbox whose one repo is `acme/acme-orders` (short name `orders`).
fn filing_world(story_team: &str, epic_team: &str) -> (FakeJira, Sandbox) {
    let world = vec![
        (
            xml_route("API-100"),
            export("API-100", "Epic", "Open", "", &[], &team_field(epic_team)),
        ),
        (
            xml_route("API-1"),
            export(
                "API-1",
                "Story",
                "To Do",
                "API-100",
                &[],
                &team_field(story_team),
            ),
        ),
    ];
    let jira = start(&world);
    let s = Sandbox::new(PRW);
    s.config(
        &json!({"me": "me", "jira_site": jira.url, "jira_team": "Mine", "tickets_dir": s.home().join("tickets"),
            "repos": [{"repo": "acme/acme-orders", "name": "orders"}]})
        .to_string(),
    );
    s.jira_login();
    (jira, s)
}

#[test]
fn sync_compares_the_folder_part_of_the_repo_not_its_short_name() {
    let (jira, s) = filing_world("", "Other");
    let named = s.prw(&["jira", "sync", "API-1", "acme-orders"]);
    assert_eq!(named.code, 0, "{}", named.err);
    assert!(s
        .home()
        .join("tickets/acme-orders/API-100/API-1/API-1.xml")
        .is_file());
    assert!(!named.err.contains("_external"), "{}", named.err);
    std::fs::remove_dir_all(s.home().join("tickets")).unwrap();
    let short = s.prw(&["jira", "sync", "API-1", "orders"]);
    assert_eq!(short.code, 0, "{}", short.err);
    assert!(s
        .home()
        .join("tickets/_external/orders/API-100/API-1/API-1.xml")
        .is_file());
    assert!(
        short.err.contains("Service orders is not ours and the Team of API-1 is '<absent>', not Mine, so it goes under _external/"),
        "{}",
        short.err
    );
    assert!(jira.writes().is_empty());
}

#[test]
fn the_story_own_team_decides_and_the_epic_team_never_does() {
    let (jira, s) = filing_world("Mine", "Other");
    let run = s.prw(&["jira", "sync", "API-1", "billing"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(s
        .home()
        .join("tickets/billing/API-100/API-1/API-1.xml")
        .is_file());
    assert!(s
        .home()
        .join("tickets/billing/API-100/API-100.xml")
        .is_file());
    assert!(!run.err.contains("_external"), "{}", run.err);
    assert!(jira.writes().is_empty());
    let (jira, s) = filing_world("Other", "Mine");
    let run = s.prw(&["jira", "sync", "API-1", "billing"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(s
        .home()
        .join("tickets/_external/billing/API-100/API-1/API-1.xml")
        .is_file());
    assert!(s
        .home()
        .join("tickets/_external/billing/API-100/API-100.xml")
        .is_file());
    assert!(
        run.err.contains("the Team of API-1 is 'Other', not Mine"),
        "{}",
        run.err
    );
    assert!(jira.writes().is_empty());
}

#[test]
fn a_story_folder_that_exists_is_written_into_whatever_service_is_named() {
    let (jira, s) = filing_world("Other", "Other");
    let there = s.home().join("tickets/acme-orders/API-100/API-1");
    std::fs::create_dir_all(&there).unwrap();
    let run = s.prw(&["jira", "sync", "API-1", "billing"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(there.join("API-1.xml").is_file());
    assert!(there.parent().unwrap().join("API-100.xml").is_file());
    assert!(!s.home().join("tickets/_external").exists());
    assert!(!s.home().join("tickets/billing").exists());
    assert!(!run.err.contains("_external"), "{}", run.err);
    assert!(jira.writes().is_empty());
}

#[test]
fn of_two_story_folders_the_one_with_work_md_wins_else_the_one_outside_external() {
    let (jira, s) = filing_world("Other", "Other");
    let outside = s.home().join("tickets/acme-orders/API-100/API-1");
    let external = s.home().join("tickets/_external/billing/API-1");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&external).unwrap();
    std::fs::write(outside.join("WORK.md"), "w").unwrap();
    assert_eq!(s.prw(&["jira", "sync", "API-1", "x"]).code, 0);
    assert!(outside.join("API-1.xml").is_file() && !external.join("API-1.xml").exists());
    std::fs::remove_file(outside.join("WORK.md")).unwrap();
    std::fs::remove_file(outside.join("API-1.xml")).unwrap();
    assert_eq!(s.prw(&["jira", "sync", "API-1", "x"]).code, 0);
    assert!(outside.join("API-1.xml").is_file() && !external.join("API-1.xml").exists());
    std::fs::write(external.join("WORK.md"), "w").unwrap();
    std::fs::remove_file(outside.join("API-1.xml")).unwrap();
    let run = s.prw(&["jira", "sync", "API-1", "x"]);
    assert!(external.join("API-1.xml").is_file() && !outside.join("API-1.xml").exists());
    assert!(
        run.err.contains("so it goes under _external/"),
        "{}",
        run.err
    );
    assert!(jira.writes().is_empty());
}
