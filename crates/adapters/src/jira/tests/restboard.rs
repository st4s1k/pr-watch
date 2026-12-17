use super::RestBoard;
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::TicketBoard;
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
