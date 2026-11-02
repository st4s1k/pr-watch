//! Tickets that start and build by themselves, end to end: `prw` run as a program in the sandbox with the fake Jira, the
//! fake gh, the fake claude and a real git remote. Plan by itself starts the To Do tickets of an active sprint inside the
//! working hours, as many as Sessions at once allows, never one an open "is blocked by" link holds; Build by itself
//! builds a ready plan inside the working hours; the card's Fully automatic switch sets Auto-fix and Auto-push of the
//! ticket's PRs, those open now and those that come.
use crate::common;

use common::jiraworld::issue;
use common::ticketworld::{check_with, github, kept, post, say, serve, setup_with, ticket};
use serde_json::{json, Value};

const IN: &str = "2026-11-02T09:01:00Z";
const NIGHT: &str = "2026-11-02T22:30:00Z";

fn blocked(key: &str, title: &str, by: &str) -> Value {
    let mut one = ticket(key, title);
    one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
    one
}

fn tickets() -> Vec<Value> {
    vec![
        ticket("API-10", "Add the void flag to orders"),
        ticket("API-11", "Add the audit line to orders"),
        blocked("API-12", "Add the export to orders", "API-9"),
        issue(
            "API-13",
            "Already moving, orders",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
    ]
}

fn state_of(w: &common::World, key: &str) -> String {
    kept(w, key)["state"].as_str().unwrap_or("").to_string()
}

#[test]
fn plan_by_itself_starts_to_do_tickets_inside_the_working_hours_up_to_sessions_at_once() {
    let (w, _jira) = setup_with(
        &tickets(),
        json!({"auto_plan": true, "at_once": 1}),
        Some(json!({"on": true, "from": "08:00", "to": "19:00"})),
    );

    // outside the working hours nothing starts
    check_with(&w, NIGHT, "auto");
    assert_eq!(state_of(&w, "API-10"), "");

    // inside: the first To Do ticket in Jira's rank starts; the second waits for room; the blocked one and the one
    // already in progress are left alone
    check_with(&w, IN, "auto");
    assert_eq!(state_of(&w, "API-10"), "read");
    assert!(
        w.session("plan-API-10-orders").is_some(),
        "its plan session"
    );
    for key in ["API-11", "API-12", "API-13"] {
        assert_eq!(state_of(&w, key), "", "{key}");
    }
    check_with(&w, "2026-11-02T09:02:00Z", "auto");
    assert_eq!(state_of(&w, "API-11"), "", "no room: Sessions at once is 1");

    // its PR is open: the session no longer counts, the next one starts
    let id = ("plan-API-10-orders", "auto");
    for word in ["plan", "planned", "build", "test", "pr"] {
        let words = ["step", "API-10", word];
        if word == "build" {
            let _ = post_build(&w);
            continue;
        }
        assert_eq!(say(&w, id, &words).code, 0, "{word}");
    }
    check_with(&w, "2026-11-02T09:03:00Z", "auto");
    assert_eq!(state_of(&w, "API-11"), "read");
    assert_eq!(state_of(&w, "API-12"), "", "an open link still blocks it");
}

/// Build it as you press it, for the walk above.
fn post_build(w: &common::World) -> Value {
    let run = w.run(
        &[],
        "",
        &["state", "move", "step", "API-10", "build_it", "--by", "you"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    Value::Null
}

#[test]
fn build_by_itself_builds_a_ready_plan_inside_the_working_hours_only() {
    let (w, _jira) = setup_with(
        &[ticket("API-10", "Add the void flag to orders")],
        json!({"auto_build": true}),
        Some(json!({"on": true, "from": "08:00", "to": "19:00"})),
    );
    let server = serve(&w, "build");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-10"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("plan-API-10-orders", "build");
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, id, &["step", "API-10", word]).code, 0);
    }
    check_with(&w, NIGHT, "later");
    assert_eq!(
        state_of(&w, "API-10"),
        "plan_ready",
        "it waits for the hours"
    );

    check_with(&w, IN, "later");
    assert_eq!(state_of(&w, "API-10"), "build");
    assert!(
        common::wait(|| common::ticketworld::sent(&w, "later", "Build it").len() == 1),
        "the same conversation goes on"
    );
    check_with(&w, "2026-11-02T09:02:00Z", "later");
    assert_eq!(
        common::ticketworld::sent(&w, "later", "Build it").len(),
        1,
        "once"
    );
    server.stop();
}

#[test]
fn the_cards_fully_automatic_switch_sets_auto_fix_and_auto_push_of_its_prs() {
    let (w, _jira) = setup_with(
        &[
            ticket("API-10", "Add the void flag to orders"),
            ticket("API-11", "Add the audit line to orders"),
        ],
        json!({}),
        None,
    );
    let server = serve(&w, "switch");
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let on = |pr: &str, name: &str| -> Option<i64> {
        db.query_row(
            "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
            [pr, name],
            |row| row.get(0),
        )
        .ok()
    };
    let refused = post(
        &server,
        "/api/tickets/auto",
        &json!({"key": "API-10", "on": false}),
    );
    assert_eq!(
        refused["ok"], false,
        "no session of PR Watch's is on it: {refused}"
    );

    // started with Fully automatic off: its PR comes with both switches off
    let started = post(
        &server,
        "/api/tickets/start",
        &json!({"key": "API-10", "full": false}),
    );
    assert_eq!(started["ok"], true, "{started}");
    github(&w, &[(167, "API-10", "open")]);
    check_with(&w, IN, "switch");
    assert_eq!(on("orders#167", "auto_fix"), Some(0));
    assert_eq!(on("orders#167", "auto_push"), Some(0));

    // the card's switch turns them on for its open PRs, and off again
    let flipped = post(
        &server,
        "/api/tickets/auto",
        &json!({"key": "API-10", "on": true}),
    );
    assert_eq!(flipped["ok"], true, "{flipped}");
    assert_eq!(on("orders#167", "auto_fix"), Some(1));
    assert_eq!(on("orders#167", "auto_push"), Some(1));
    post(
        &server,
        "/api/tickets/auto",
        &json!({"key": "API-10", "on": false}),
    );
    check_with(&w, "2026-11-02T09:02:00Z", "switch");
    assert_eq!(
        on("orders#167", "auto_fix"),
        Some(0),
        "a check does not set it again"
    );
    server.stop();
}
