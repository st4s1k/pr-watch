//! The act of moving a ticket into the active sprint (a Jira write), end to end with the fake Jira: Start on a ticket
//! of a future sprint adds it, or its story when it is a subtask, to the active sprint of the same board with one
//! POST; a ticket already in the active sprint and a board with no active sprint send none; a failed call is in Errors
//! and does not hold the start.
use crate::common;

use common::gitworld;
use common::jiraworld::issue;
use common::ticketworld::{check, jira_with, post, serve, world_of, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

const SPRINT: &str = "GET /rest/agile/1.0/sprint/42";
const BOARD: &str = "GET /rest/agile/1.0/board/7/sprint";
const ADD: &str = "POST /rest/agile/1.0/sprint/43/issue";

fn world(tickets: &[Value], agile: &[(&str, &str)]) -> (World, FakeJira) {
    let jira = jira_with(tickets, agile);
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let _remote = gitworld::remote(&w.s);
    check(&w, T0);
    (w, jira)
}

fn agile() -> [(&'static str, &'static str); 3] {
    [
        (SPRINT, r#"{"id": 42, "originBoardId": 7}"#),
        (BOARD, r#"{"values": [{"id": 43, "state": "active"}]}"#),
        (ADD, ""),
    ]
}

fn story(key: &str, state: &str) -> Value {
    issue(
        key,
        "Add the void flag to orders",
        "Story",
        ("To Do", "new"),
        Some(state),
    )
}

fn adds(jira: &FakeJira) -> Vec<Value> {
    jira.writes()
        .iter()
        .filter(|one| one.path == "/rest/agile/1.0/sprint/43/issue")
        .map(|one| serde_json::from_str(&one.body).unwrap())
        .collect()
}

#[test]
fn start_on_a_future_sprint_ticket_adds_it_to_the_boards_active_sprint_once() {
    let (w, jira) = world(&[story("API-1", "future")], &agile());
    let server = serve(&w, "sprint");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-1"}));
    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(adds(&jira), [json!({"issues": ["API-1"]})]);
    assert_eq!(jira.writes().len(), 1, "that one POST and nothing else");
    server.stop();
}

#[test]
fn start_on_a_subtask_moves_its_story_and_an_active_sprint_ticket_sends_nothing() {
    let mut sub = story("API-12", "future");
    sub["fields"]["issuetype"] = json!({"name": "Sub-task", "subtask": true});
    sub["fields"]["parent"] = json!({"key": "API-11", "fields": {"summary": "The story"}});
    sub["fields"]
        .as_object_mut()
        .unwrap()
        .remove("customfield_10020");
    let (w, jira) = world(
        &[story("API-11", "future"), sub, story("API-2", "active")],
        &agile(),
    );
    let server = serve(&w, "subtask");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-12"}));
    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(
        adds(&jira),
        [json!({"issues": ["API-11"]})],
        "the story moves"
    );
    let before = jira.writes().len();
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-2"}));
    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(jira.writes().len(), before, "already in the active sprint");
    server.stop();
}

#[test]
fn a_board_with_no_active_sprint_sends_nothing_and_a_failed_call_is_in_errors_and_holds_nothing() {
    let none = [
        (SPRINT, r#"{"id": 42, "originBoardId": 7}"#),
        (BOARD, r#"{"values": []}"#),
    ];
    let (w, jira) = world(&[story("API-1", "future")], &none);
    let server = serve(&w, "none");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-1"}))["ok"],
        true
    );
    assert!(jira.writes().is_empty(), "no active sprint: no move");
    server.stop();

    let (w, _jira) = world(&[story("API-1", "future")], &[]);
    let server = serve(&w, "failed");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-1"}));
    assert_eq!(
        started["ok"], true,
        "a failed move does not hold the start: {started}"
    );
    let errors = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
    assert!(
        errors.contains("API-1: its move into the active sprint failed"),
        "{errors}"
    );
    server.stop();
}
