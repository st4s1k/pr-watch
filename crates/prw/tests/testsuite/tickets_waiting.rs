//! What a ticket's row says while it waits for PR Watch, end to end with the fake Jira, gh and claude: "Queued · 1st"
//! and on, in the order Plan by itself takes the tickets, while its switch is on; "Builds by itself · waiting since
//! HH:MM" on a ready plan while Build by itself is on. With the switches off the rows say neither.
use crate::common;

use common::ticketworld::{
    check_with, post, row, save_tickets, say, serve, setup_with, stage, ticket,
};
use serde_json::{json, Value};

const IN: &str = "2026-11-02T09:01:00Z";
const NIGHT: &str = "2026-11-02T22:30:00Z";

fn hours() -> Option<Value> {
    Some(json!({"on": true, "from": "08:00", "to": "19:00"}))
}

fn blocked(key: &str, by: &str) -> Value {
    let mut one = ticket(key, "Add the export to orders");
    one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
    one
}

#[test]
fn a_ticket_plan_by_itself_starts_next_says_queued_with_its_place() {
    let tickets = [
        ticket("API-10", "Add the void flag to orders"),
        ticket("API-11", "Add the audit line to orders"),
        blocked("API-12", "API-9"),
        ticket("API-13", "Add the totals to orders"),
    ];
    let (w, jira) = setup_with(&tickets, json!({"auto_plan": false}), hours());

    // Plan by itself off: no row is queued
    check_with(&w, IN, "queue");
    assert_eq!(row(&w, "API-11")["now"], Value::Null);

    // on, one session at a time: the first starts, the others stand in line; the blocked one is not in it
    save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 1}), hours());
    check_with(&w, IN, "queue");
    assert_eq!(row(&w, "API-10")["stage"]["state"], "read", "it started");
    let said = |key: &str| row(&w, key)["now"]["text"].clone();
    assert_eq!(said("API-11"), "Queued · 1st");
    assert_eq!(said("API-13"), "Queued · 2nd");
    assert_eq!(
        row(&w, "API-12")["now"],
        Value::Null,
        "an open link blocks it"
    );
    assert_eq!(row(&w, "API-11")["now"]["kind"], "queued");
    assert!(row(&w, "API-11")["now"]["title"]
        .as_str()
        .unwrap()
        .contains("Sessions at once: 1"));
}

#[test]
fn a_ready_plan_says_it_builds_by_itself_since_when_and_with_the_switch_off_it_waits_for_you() {
    let (w, jira) = setup_with(
        &[ticket("API-10", "Add the void flag to orders")],
        json!({"auto_build": true}),
        hours(),
    );
    let server = serve(&w, "waiting");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-10"}))["ok"],
        true
    );
    let id = ("plan-API-10-orders", "waiting");
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, id, &["step", "API-10", word]).code, 0);
    }
    check_with(&w, NIGHT, "waiting"); // outside the hours: the plan waits
    let text = stage(&w, "API-10")["text"].as_str().unwrap().to_string();
    let since = text
        .strip_prefix("Builds by itself · waiting since ")
        .unwrap_or_else(|| panic!("{text}"));
    assert!(
        since.len() == 5
            && since.as_bytes()[2] == b':'
            && since.replace(':', "").parse::<u32>().is_ok(),
        "HH:MM: {text}"
    );

    save_tickets(&w, &jira, json!({"auto_build": false}), hours());
    assert_eq!(stage(&w, "API-10")["text"], "Plan ready · yours");
    server.stop();
}
