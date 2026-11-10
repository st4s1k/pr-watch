//! A ticket row whose session runs links to its card on My PRs (`onPrs`); a row nothing runs on has no link.
use crate::common;

use common::ticketworld::{check, github, post, row, serve, setup, ticket};
use serde_json::{json, Value};

#[test]
fn a_row_whose_session_runs_links_to_its_card_on_my_prs() {
    let (w, _jira) = setup(&[
        ticket("API-6003", "Add the void flag"),
        ticket("API-6004", "Fix the rounding"),
    ]);
    let server = serve(&w, "onprs");
    assert_eq!(row(&w, "API-6003")["onPrs"], Value::Null);

    let started = post(&server, "/api/tickets/start", &json!({"key": "API-6003"}));
    assert_eq!(started["ok"], true, "{started}");
    let running = row(&w, "API-6003");
    assert_eq!(running["onPrs"], "#my-prs/ticket/API-6003", "{running}");
    assert_eq!(running["button"], Value::Null, "{running}");
    assert_eq!(
        row(&w, "API-6004")["onPrs"],
        Value::Null,
        "nothing runs on the other"
    );
    server.stop();
}

#[test]
fn a_start_refused_for_a_pr_on_the_ticket_names_the_pr_and_leaves_one_line_in_the_log() {
    let (w, _jira) = setup(&[ticket("API-6003", "Add the void flag")]);
    github(&w, &[(167, "API-6003", "open")]);
    check(&w, "2026-11-02T09:00:00Z");
    let server = serve(&w, "refused");

    let refused = post(&server, "/api/tickets/start", &json!({"key": "API-6003"}));
    assert_eq!(refused["ok"], false, "{refused}");
    let message = refused["message"].as_str().unwrap_or("");
    assert!(message.contains("#167"), "the PR is named: {refused}");
    server.stop();

    let log = std::fs::read_to_string(w.s.state().join("logs/actions.log")).unwrap_or_default();
    let lines: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("tickets: API-6003 start refused: "))
        .collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(lines[0].ends_with(message), "{log}");
}
