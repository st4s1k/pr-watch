//! Start on the story row (`ticketsubs.js`, `ticketcard.js`), end to end with the fake Jira: one press on a story of a
//! future sprint starts its first subtask and lines up the next, and no sprint call is made. The subtask rows show
//! their place in the order. Stop on the story ends the chain: no later subtask starts when the first PR opens.
use crate::common;

use common::gitworld;
use common::jiraworld::issue;
use common::ticketworld::{check, github, jira_with, kept, post, row, serve, sub, world_of, T0};
use common::World;
use serde_json::{json, Value};

const AGILE: [(&str, &str); 3] = [
    (
        "GET /rest/agile/1.0/sprint/42",
        r#"{"id": 42, "originBoardId": 7}"#,
    ),
    (
        "GET /rest/agile/1.0/board/7/sprint",
        r#"{"values": [{"id": 43, "state": "active"}]}"#,
    ),
    ("POST /rest/agile/1.0/sprint/43/issue", ""),
];

/// The story API-11 of a future sprint with the subtasks API-12 and API-13, read.
fn world() -> (World, testkit::FakeJira) {
    let story = issue(
        "API-11",
        "Add the void flag to orders",
        "Story",
        ("To Do", "new"),
        Some("future"),
    );
    let jira = jira_with(
        &[
            story,
            sub("API-12", ("To Do", "new"), "API-11"),
            sub("API-13", ("To Do", "new"), "API-11"),
        ],
        &AGILE,
    );
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let _remote = gitworld::remote(&w.s);
    check(&w, T0);
    (w, jira)
}

fn start_the_story(server: &common::server::Server) {
    let started = post(server, "/api/tickets/start", &json!({"key": "API-11"}));
    assert_eq!(started["ok"], true, "{started}");
}

#[test]
fn start_on_a_future_sprint_story_moves_no_sprint_and_starts_its_first_subtask() {
    let (w, jira) = world();
    assert_eq!(row(&w, "API-12")["turn"]["place"], "1st");
    assert_eq!(row(&w, "API-13")["turn"]["place"], "2nd");
    let server = serve(&w, "story");
    start_the_story(&server);
    assert!(
        jira.writes()
            .iter()
            .all(|one| !one.path.starts_with("/rest/agile/1.0/sprint/")),
        "the sprint is left as it is: {:?}",
        jira.writes()
    );
    assert_eq!(kept(&w, "API-12")["state"], "read");
    assert_eq!(kept(&w, "API-13")["state"], "waits");
    assert_eq!(
        kept(&w, "API-11"),
        Value::Null,
        "the story has no step of its own"
    );
    assert_eq!(row(&w, "API-13")["turn"]["place"], "next");
    server.stop();
}

#[test]
fn stop_on_the_story_ends_the_chain() {
    let (w, _jira) = world();
    let server = serve(&w, "chain");
    start_the_story(&server);
    let stopped = post(&server, "/api/tickets/stop", &json!({"key": "API-11"}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(kept(&w, "API-12")["state"], "stopped");
    assert_eq!(kept(&w, "API-13"), Value::Null);
    github(&w, &[(7, "API-12", "open")]);
    check(&w, "2026-11-02T09:05:00Z");
    assert_eq!(
        kept(&w, "API-13"),
        Value::Null,
        "the next subtask does not start from a stopped story"
    );
    server.stop();
}

#[test]
fn a_story_under_an_epic_of_yours_keeps_its_own_start() {
    let epic = issue(
        "API-20",
        "The epic",
        "Epic",
        ("In Progress", "indeterminate"),
        Some("active"),
    );
    let mut story = issue(
        "API-21",
        "A story under it",
        "Story",
        ("To Do", "new"),
        Some("active"),
    );
    story["fields"]["parent"] = json!({"key": "API-20", "fields": {"summary": "The epic"}});
    let jira = jira_with(&[epic, story], &[]);
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let _remote = gitworld::remote(&w.s);
    check(&w, T0);
    assert_eq!(
        row(&w, "API-21")["button"],
        json!({"label": "Start", "act": "start", "primary": false})
    );
}

#[test]
fn a_stopped_first_subtask_has_its_resume_and_the_story_no_start() {
    let (w, _jira) = world();
    let server = serve(&w, "resume");
    start_the_story(&server);
    let stopped = post(&server, "/api/tickets/stop", &json!({"key": "API-11"}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(
        row(&w, "API-12")["button"]["label"],
        "Resume",
        "the stopped subtask keeps its own"
    );
    assert_eq!(row(&w, "API-11")["button"], Value::Null);
    assert_eq!(row(&w, "API-11")["stop"], Value::Null, "nothing runs");
    server.stop();
}
