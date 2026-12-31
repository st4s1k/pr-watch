use super::RestBoard;
use prw_core::jira::Fail;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::{json, Value};
use testkit::FakeJira;

#[test]
fn rest_board_check_login_does_not_build_http_client() {
    let board = RestBoard::with("https://example.test", "me@example.test", "secret");
    board.check_login().unwrap();
    assert!(!board.client_started());
}

#[test]
fn rest_board_testing_jql_quotes_status_names() {
    assert_eq!(
        RestBoard::testing_jql(&[]),
        "assignee = currentUser() ORDER BY Rank ASC"
    );
    assert_eq!(
        RestBoard::testing_jql(&["In Testing".into(), "Say \"hi\"".into()]),
        "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
    );
}

#[test]
fn rest_board_set_sprint_posts_issue_to_agile_sprint_endpoint() {
    let jira = FakeJira::start(&[("POST /rest/agile/1.0/sprint/42/issue", "")]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key: TicketKey = "PRJ-12".parse().unwrap();

    board.set_sprint(&key, 42).unwrap();

    let writes = jira.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].method, "POST");
    assert_eq!(writes[0].path, "/rest/agile/1.0/sprint/42/issue");
    let body: Value = serde_json::from_str(&writes[0].body).unwrap();
    assert_eq!(body, json!({"issues": ["PRJ-12"]}));
}

#[test]
fn rest_board_clear_flagged_puts_an_empty_list_for_each_flagged_field() {
    let fields = r#"[
        {"id": "customfield_10021", "name": "Flagged"},
        {"id": "customfield_10022", "name": "Flagged"},
        {"id": "customfield_10020", "name": "Sprint"}
    ]"#;
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/field", fields),
        ("PUT /rest/api/3/issue/PRJ-12", ""),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key: TicketKey = "PRJ-12".parse().unwrap();

    board.clear_flagged(&key).unwrap();

    let writes = jira.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].method, "PUT");
    let body: Value = serde_json::from_str(&writes[0].body).unwrap();
    assert_eq!(
        body,
        json!({"fields": {"customfield_10021": [], "customfield_10022": []}})
    );
}

#[test]
fn rest_board_clear_flagged_writes_nothing_when_jira_has_no_flagged_field() {
    let jira = FakeJira::start(&[(
        "GET /rest/api/3/field",
        r#"[{"id": "customfield_10020", "name": "Sprint"}]"#,
    )]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key: TicketKey = "PRJ-12".parse().unwrap();

    board.clear_flagged(&key).unwrap();

    assert!(jira.writes().is_empty());
}

#[test]
fn rest_board_project_sprints_lists_deduplicated_active_and_future_sprints() {
    let jira = FakeJira::start(&[
        (
            "GET /rest/agile/1.0/board?projectKeyOrId=PRJ&type=scrum",
            r#"{"values": [{"id": 7}, {"id": 8}]}"#,
        ),
        (
            "GET /rest/agile/1.0/board/7/sprint?state=active,future",
            r#"{"values": [{"id": 42, "name": "Sprint 42", "state": "active"}, {"id": 43, "name": "Sprint 43", "state": "future"}]}"#,
        ),
        (
            "GET /rest/agile/1.0/board/8/sprint?state=active,future",
            r#"{"values": [{"id": 42, "name": "Sprint 42", "state": "active"}]}"#,
        ),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    let sprints = board.project_sprints("PRJ").unwrap();

    assert_eq!(sprints.len(), 2);
    assert_eq!(sprints[0].id, Some(42));
    assert_eq!(sprints[0].name, "Sprint 42");
    assert_eq!(sprints[0].state, "active");
    assert_eq!(sprints[1].id, Some(43));
    assert_eq!(sprints[1].name, "Sprint 43");
    assert_eq!(sprints[1].state, "future");
}

#[test]
fn rest_board_edits_a_comment_quietly_only_when_asked_to() {
    let jira = FakeJira::start(&[("PUT /rest/api/3/issue/PRJ-12/comment/9", r#"{"id": "9"}"#)]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key: TicketKey = "PRJ-12".parse().unwrap();
    let body = RichText::from(json!({"type": "doc", "version": 1, "content": []}));

    board.edit_comment(&key, "9", &body).unwrap();
    board.edit_comment_quietly(&key, "9", &body).unwrap();

    let paths: Vec<String> = jira.writes().into_iter().map(|one| one.path).collect();
    assert_eq!(
        paths,
        [
            "/rest/api/3/issue/PRJ-12/comment/9",
            "/rest/api/3/issue/PRJ-12/comment/9?notifyUsers=false"
        ]
    );
}

#[test]
fn a_batch_jira_cuts_at_50_is_read_whole_in_its_2_pages_and_no_more() {
    let issues: Vec<Value> = (1..=100)
        .map(|n| sample_issue(&format!("PRJ-{n}"), "One"))
        .collect();
    let jira = FakeJira::start_searching(
        &[],
        testkit::JiraSearch::of("POST /rest/api/3/search/jql", issues, "me-id", 50),
    );
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let keys: Vec<TicketKey> = (1..=100).map(|n| tk(&format!("PRJ-{n}"))).collect();

    let read = board.read_tickets(&keys, TicketScope::Print);

    assert_eq!(read.len(), 100);
    assert!(
        read.iter()
            .all(|one| matches!(&one.result, Ok(Some(ticket)) if ticket.key == one.key)),
        "{:?}",
        read.iter().map(|one| &one.result).collect::<Vec<_>>()
    );
    assert_eq!(jira.seen().len(), 2, "{:?}", jira.seen());
}

fn tk(key: &str) -> TicketKey {
    key.parse().unwrap()
}

fn sample_issue(key: &str, summary: &str) -> Value {
    json!({
        "key": key,
        "fields": {
            "summary": summary,
            "updated": "2026-12-01T10:00:00.000+0000",
            "status": {"name": "In Progress"},
            "description": null,
            "comment": {"comments": [], "total": 0},
            "issuetype": {"subtask": false},
            "customfield_10020": [{
                "id": 22,
                "name": "Sprint 22",
                "state": "active"
            }]
        }
    })
}

#[test]
fn rest_board_field_list_failure_errors_instead_of_dropping_sprints() {
    let issue = sample_issue("PRJ-1", "One").to_string();
    let search = json!({"issues": [sample_issue("PRJ-1", "One")]}).to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/field", "502 {}"),
        ("POST /rest/api/3/search/jql", &search),
        ("GET /rest/api/3/issue/PRJ-1", &issue),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key = tk("PRJ-1");

    let mine = board.my_tickets(&[]).unwrap_err();
    assert_eq!(mine.status(), Some(502), "{mine:?}");
    let check = board.read_ticket(&key, TicketScope::Check).unwrap_err();
    assert_eq!(check.status(), Some(502), "{check:?}");
    let subs = board.subtasks_of(std::slice::from_ref(&key)).unwrap_err();
    assert_eq!(subs.status(), Some(502), "{subs:?}");
    let sprint_one = board.read_ticket(&key, TicketScope::Sprints).unwrap_err();
    assert_eq!(sprint_one.status(), Some(502), "{sprint_one:?}");
    let sprint_batch = board.read_tickets(std::slice::from_ref(&key), TicketScope::Sprints);
    assert_eq!(sprint_batch.len(), 1);
    assert_eq!(
        sprint_batch[0].result.as_ref().unwrap_err().status(),
        Some(502)
    );
}

#[test]
fn rest_board_does_not_cache_failed_or_malformed_field_list() {
    let fields = r#"[{"id": "customfield_10020", "name": "Sprint"}]"#;
    let search = json!({"issues": [sample_issue("PRJ-1", "One")]}).to_string();

    let jira_502 = FakeJira::start(&[
        ("GET /rest/api/3/field", "502 {}"),
        ("GET /rest/api/3/field", fields),
        ("POST /rest/api/3/search/jql", &search),
    ]);
    let board_502 = RestBoard::with(&jira_502.url, "me@example.test", "secret");
    assert!(board_502.my_tickets(&[]).is_err());
    let second = board_502.my_tickets(&[]).unwrap();
    assert!(second.has_sprints);
    assert_eq!(
        second.tickets[0].sprints.as_ref().unwrap()[0].name,
        "Sprint 22"
    );

    let jira_obj = FakeJira::start(&[
        ("GET /rest/api/3/field", "{}"),
        ("GET /rest/api/3/field", fields),
        ("POST /rest/api/3/search/jql", &search),
    ]);
    let board_obj = RestBoard::with(&jira_obj.url, "me@example.test", "secret");
    let err = board_obj.my_tickets(&[]).unwrap_err();
    assert!(matches!(err, Fail::Failed { status: None, .. }), "{err:?}");
    let recovered = board_obj.my_tickets(&[]).unwrap();
    assert!(recovered.has_sprints);
    assert_eq!(
        recovered.tickets[0].sprints.as_ref().unwrap()[0].name,
        "Sprint 22"
    );
}

#[test]
fn rest_board_batch_reads_follow_next_page_token() {
    let fields = r#"[{"id": "customfield_10020", "name": "Sprint"}]"#;
    let page1 = json!({
        "issues": [sample_issue("PRJ-1", "First")],
        "nextPageToken": "tok-2",
        "isLast": false
    })
    .to_string();
    let page2 = json!({
        "issues": [sample_issue("PRJ-2", "Second")],
        "isLast": true
    })
    .to_string();
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];

    for scope in [
        TicketScope::Print,
        TicketScope::Changes,
        TicketScope::Sprints,
    ] {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/field", fields),
            ("POST /rest/api/3/search/jql ~tok-2", &page2),
            ("POST /rest/api/3/search/jql", &page1),
        ]);
        let board = RestBoard::with(&jira.url, "me@example.test", "secret");
        let batch = board.read_tickets(&keys, scope);
        assert_eq!(batch.len(), 2, "{scope:?}");
        assert!(
            batch[0].result.as_ref().unwrap().is_some(),
            "{scope:?} first"
        );
        assert!(
            batch[1].result.as_ref().unwrap().is_some(),
            "{scope:?} second"
        );
    }
}

#[test]
fn rest_board_batch_reads_error_when_search_has_no_issues_list() {
    let fields = r#"[{"id": "customfield_10020", "name": "Sprint"}]"#;
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];

    for scope in [
        TicketScope::Print,
        TicketScope::Changes,
        TicketScope::Sprints,
    ] {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/field", fields),
            ("POST /rest/api/3/search/jql", "{}"),
        ]);
        let board = RestBoard::with(&jira.url, "me@example.test", "secret");
        let batch = board.read_tickets(&keys, scope);
        assert_eq!(batch.len(), 2, "{scope:?}");
        for item in batch {
            let err = item.result.unwrap_err();
            assert!(
                matches!(err, Fail::Failed { status: None, .. }),
                "{scope:?} {err:?}"
            );
        }
    }
}

#[test]
fn rest_board_batch_reads_error_when_second_page_fails() {
    let page1 = json!({
        "issues": [sample_issue("PRJ-1", "First")],
        "nextPageToken": "tok-2",
        "isLast": false
    })
    .to_string();
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/search/jql ~tok-2", "502 {}"),
        ("POST /rest/api/3/search/jql", &page1),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];

    let batch = board.read_tickets(&keys, TicketScope::Print);
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[1].result.as_ref().unwrap_err().status(), Some(502));
}

#[test]
fn rest_board_batch_reads_return_none_for_key_missing_after_last_page() {
    let page1 = json!({
        "issues": [sample_issue("PRJ-1", "First")],
        "isLast": true
    })
    .to_string();
    let jira = FakeJira::start(&[("POST /rest/api/3/search/jql", &page1)]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];

    let batch = board.read_tickets(&keys, TicketScope::Print);
    assert_eq!(batch.len(), 2);
    assert!(batch[0].result.as_ref().unwrap().is_some());
    assert!(batch[1].result.as_ref().unwrap().is_none());
}

#[test]
fn rest_board_batch_reads_error_when_page_limit_reached_with_token() {
    let page = json!({
        "issues": [sample_issue("PRJ-1", "First")],
        "nextPageToken": "tok-more",
        "isLast": false
    })
    .to_string();
    let jira = FakeJira::start(&[("POST /rest/api/3/search/jql", &page)]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];

    let batch = board.read_tickets(&keys, TicketScope::Print);
    assert_eq!(batch.len(), 2);
    for item in batch {
        let err = item.result.unwrap_err();
        assert!(matches!(err, Fail::Failed { status: None, .. }), "{err:?}");
    }
}

#[test]
fn my_tickets_reads_two_pages_with_descriptions_in_order() {
    let doc_one = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "First page doc"}]}]
    });
    let doc_two = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Second page doc"}]}]
    });
    let mut first = sample_issue("PRJ-1", "First");
    first["fields"]["description"] = doc_one.clone();
    let mut second = sample_issue("PRJ-2", "Second");
    second["fields"]["description"] = doc_two.clone();
    let page1 = json!({
        "issues": [first],
        "nextPageToken": "tok-2",
        "isLast": false
    })
    .to_string();
    let page2 = json!({
        "issues": [second],
        "isLast": true
    })
    .to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/field", "[]"),
        ("POST /rest/api/3/search/jql ~tok-2", &page2),
        ("POST /rest/api/3/search/jql", &page1),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    let list = board.my_tickets(&[]).unwrap();

    assert_eq!(list.tickets.len(), 2);
    assert_eq!(list.tickets[0].key.as_str(), "PRJ-1");
    assert_eq!(list.tickets[0].description, doc_one);
    assert_eq!(list.tickets[1].key.as_str(), "PRJ-2");
    assert_eq!(list.tickets[1].description, doc_two);
}

#[test]
fn my_tickets_keeps_a_ticket_listed_on_two_pages_once_as_first_read() {
    let page1 = json!({
        "issues": [sample_issue("PRJ-1", "First"), sample_issue("PRJ-2", "Second")],
        "nextPageToken": "tok-2",
        "isLast": false
    })
    .to_string();
    let page2 = json!({
        "issues": [sample_issue("PRJ-2", "Second again"), sample_issue("PRJ-3", "Third")],
        "isLast": true
    })
    .to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/field", "[]"),
        ("POST /rest/api/3/search/jql ~tok-2", &page2),
        ("POST /rest/api/3/search/jql", &page1),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    let list = board.my_tickets(&[]).unwrap();

    let read: Vec<(&str, &str)> = list
        .tickets
        .iter()
        .map(|ticket| (ticket.key.as_str(), ticket.summary.as_str()))
        .collect();
    assert_eq!(
        read,
        [("PRJ-1", "First"), ("PRJ-2", "Second"), ("PRJ-3", "Third")]
    );
}

#[test]
fn list_reads_omit_description_field_while_print_batch_keeps_it() {
    let search = json!({"issues": [sample_issue("PRJ-1", "One")], "isLast": true}).to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/field", "[]"),
        ("POST /rest/api/3/search/jql", &search),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key = tk("PRJ-1");

    board.my_tickets(&[]).unwrap();
    board.subtasks_of(std::slice::from_ref(&key)).unwrap();
    board.read_tickets(std::slice::from_ref(&key), TicketScope::Print);

    let bodies: Vec<Value> = jira
        .seen()
        .into_iter()
        .filter(|req| req.path == "/rest/api/3/search/jql")
        .map(|req| serde_json::from_str(&req.body).unwrap())
        .collect();
    assert_eq!(bodies.len(), 3);
    for list_body in &bodies[..2] {
        let fields = list_body["fields"].as_array().unwrap();
        assert!(
            !fields.iter().any(|one| one == "description"),
            "list read should not ask for description: {fields:?}"
        );
    }
    let print_fields = bodies[2]["fields"].as_array().unwrap();
    assert!(
        print_fields.iter().any(|one| one == "description"),
        "print read must keep description: {print_fields:?}"
    );
}

#[test]
fn descriptions_fetches_only_description_field_by_key_and_skips_empty_input() {
    let doc_one = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Alpha"}]}]
    });
    let doc_two = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Beta"}]}]
    });
    let page1 = json!({
        "issues": [{"key": "PRJ-1", "fields": {"description": doc_one}}],
        "nextPageToken": "tok-2",
        "isLast": false
    })
    .to_string();
    let page2 = json!({
        "issues": [{"key": "PRJ-2", "fields": {"description": doc_two}}],
        "isLast": true
    })
    .to_string();
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/search/jql ~tok-2", &page2),
        ("POST /rest/api/3/search/jql", &page1),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    assert!(board.descriptions(&[]).unwrap().is_empty());
    assert!(jira.seen().is_empty());

    let got = board.descriptions(&[tk("PRJ-1"), tk("PRJ-2")]).unwrap();
    assert_eq!(got.get(&tk("PRJ-1")), Some(&doc_one));
    assert_eq!(got.get(&tk("PRJ-2")), Some(&doc_two));

    let seen = jira.seen();
    assert_eq!(seen.len(), 2);
    let body: Value = serde_json::from_str(&seen[0].body).unwrap();
    assert_eq!(body["fields"], json!(["description"]));
    assert_eq!(body["jql"], json!("key in (PRJ-1, PRJ-2)"));
}

#[test]
fn rest_board_edit_ticket_sends_parent_and_description_put_bodies() {
    use prw_core::ticketboard::ticketfields::TicketFields;

    let jira = FakeJira::start(&[("PUT /rest/api/3/issue/PRJ-12", "")]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");
    let key = tk("PRJ-12");
    let parent = tk("PRJ-1");
    let doc = json!({"type": "doc", "version": 1, "content": []});

    board
        .edit_ticket(
            &key,
            &TicketFields::from(json!({"parent": {"key": parent.as_str()}})),
        )
        .unwrap();
    board
        .edit_ticket(&key, &TicketFields::from(json!({"description": doc})))
        .unwrap();

    let writes = jira.writes();
    assert_eq!(writes.len(), 2);
    assert_eq!(writes[0].method, "PUT");
    assert_eq!(writes[0].path, "/rest/api/3/issue/PRJ-12");
    assert_eq!(writes[0].body, r#"{"fields":{"parent":{"key":"PRJ-1"}}}"#);
    assert_eq!(writes[1].method, "PUT");
    assert_eq!(writes[1].path, "/rest/api/3/issue/PRJ-12");
    assert_eq!(
        writes[1].body,
        r#"{"fields":{"description":{"content":[],"type":"doc","version":1}}}"#
    );
}

#[test]
fn rest_board_comments_and_changelog_stop_at_page_cap() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let serve_capped = |body: &'static str| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(AtomicUsize::new(0));
        let seen_in = Arc::clone(&seen);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let n = seen_in.fetch_add(1, Ordering::SeqCst) + 1;
                let (status, payload) = if n <= super::PAGES {
                    ("200 OK", body)
                } else {
                    ("500 Internal Server Error", "{}")
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        (url, seen)
    };

    let (comments_url, comments_seen) = serve_capped(r#"{"comments":[{"id":"1"}],"total":999999}"#);
    let comments = RestBoard::with(&comments_url, "me@example.test", "secret")
        .comments(&tk("PRJ-1"))
        .unwrap();
    assert_eq!(comments.len(), super::PAGES);
    assert_eq!(comments_seen.load(Ordering::SeqCst), super::PAGES);

    let (log_url, log_seen) = serve_capped(r#"{"values":[{"id":"1","items":[]}],"isLast":false}"#);
    let entries = RestBoard::with(&log_url, "me@example.test", "secret")
        .changelog(&tk("PRJ-1"))
        .unwrap();
    assert_eq!(entries.len(), super::PAGES);
    assert_eq!(log_seen.load(Ordering::SeqCst), super::PAGES);
}

#[test]
fn find_people_url_encodes_query_and_status_samples_escapes_jql_values() {
    let search = json!({"issues": [], "isLast": true}).to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/user/search", "[]"),
        ("POST /rest/api/3/search/jql", &search),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    board.find_people("ana&maxResults=100#top 100%").unwrap();
    board
        .status_samples(
            "PRJ\" OR 1=1 \\",
            "Bug\" AND project=\"X",
            &["In \"Progress\"\\QA".to_string()],
        )
        .unwrap();

    let seen = jira.seen();
    let people_req = seen
        .iter()
        .find(|req| req.path.starts_with("/rest/api/3/user/search"))
        .expect("find_people request");
    assert_eq!(
        people_req.path,
        "/rest/api/3/user/search?query=ana%26maxResults%3D100%23top%20100%25"
    );

    let sample_req = seen
        .iter()
        .find(|req| req.path == "/rest/api/3/search/jql")
        .expect("status_samples request");
    let body: Value = serde_json::from_str(&sample_req.body).unwrap();
    assert_eq!(
        body["jql"],
        r#"project = "PRJ\" OR 1=1 \\" AND status in ("In \"Progress\"\\QA") AND issuetype = "Bug\" AND project=\"X""#
    );
}

#[test]
fn rest_board_discovers_requests_and_parses_flagged_custom_field() {
    let fields = r#"[
        {"id": "customfield_10020", "name": "Sprint"},
        {"id": "customfield_10021", "name": "Flagged"}
    ]"#;
    let search = json!({
        "issues": [
            {
                "key": "PRJ-1",
                "fields": {
                    "summary": "Flagged item",
                    "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                    "customfield_10021": [{"id": "10019", "value": "Impediment"}]
                }
            },
            {
                "key": "PRJ-2",
                "fields": {
                    "summary": "Clear item",
                    "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                    "customfield_10021": []
                }
            }
        ],
        "isLast": true
    })
    .to_string();
    let jira = FakeJira::start(&[
        ("GET /rest/api/3/field", fields),
        ("POST /rest/api/3/search/jql", &search),
    ]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    let list = board.my_tickets(&[]).unwrap();

    assert_eq!(list.tickets.len(), 2);
    assert!(list.tickets[0].flagged);
    assert!(!list.tickets[1].flagged);

    let search_req = jira
        .seen()
        .into_iter()
        .find(|req| req.path == "/rest/api/3/search/jql")
        .expect("search request");
    let body: Value = serde_json::from_str(&search_req.body).unwrap();
    let requested = body["fields"].as_array().expect("fields list");
    assert!(
        requested.iter().any(|one| one == "customfield_10021"),
        "{requested:?}"
    );
}

#[test]
fn rest_board_rejects_attachment_id_traversal_without_sending_requests() {
    let jira = FakeJira::start(&[("GET /rest/api/3/myself", r#"{"accountId": "me"}"#)]);
    let board = RestBoard::with(&jira.url, "me@example.test", "secret");

    for bad in ["../../myself", "10/20", ""] {
        let bytes_err = board.attachment_bytes(bad).unwrap_err();
        assert!(
            matches!(bytes_err, Fail::Failed { status: None, .. }),
            "attachment_bytes({bad:?}): {bytes_err:?}"
        );
        let thumb_err = board.attachment_thumb(bad, 480, 240).unwrap_err();
        assert!(
            matches!(thumb_err, Fail::Failed { status: None, .. }),
            "attachment_thumb({bad:?}): {thumb_err:?}"
        );
    }

    assert!(jira.seen().is_empty(), "{:?}", jira.seen());
    assert!(!board.client_started());
}
