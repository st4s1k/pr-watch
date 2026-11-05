//! A ticket in testing stays yours, end to end with the fake Jira: with Settings › Tickets' Testing statuses named,
//! the search also asks for tickets you had that sit in a testing status now (by its words, "test" or "QA", or Settings'
//! names that Jira has a status of), and such a ticket a tester has is still on your tab, not grey as theirs.
use crate::common;

use common::ticketworld::{check, jira_with, row, ticket, world_of};
use serde_json::{json, Value};

const STATUSES: &str = r#"[{"name": "To Do"}, {"name": "In Testing"}, {"name": "Verify"}, {"name": "Ready for QA"},
    {"name": "Closed"}]"#;

fn tester_has(key: &str, status: &str) -> Value {
    let mut one = ticket(key, "Add the void flag to orders");
    one["fields"]["status"] = json!({"name": status, "statusCategory": {"key": "indeterminate"}});
    one["fields"]["assignee"] = json!({"accountId": "tess-id", "displayName": "Tess"});
    one
}

fn queries(jira: &testkit::FakeJira) -> Vec<String> {
    jira.seen()
        .iter()
        .filter(|one| one.path == "/rest/api/3/search/jql")
        .map(|one| {
            serde_json::from_str::<Value>(&one.body).unwrap()["jql"]
                .as_str()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

#[test]
fn a_ticket_in_a_testing_status_stays_yours_with_a_tester_and_the_search_asks_for_it() {
    let jira = jira_with(
        &[
            tester_has("API-1", "Verify"),
            tester_has("API-2", "In Review"),
        ],
        &[("GET /rest/api/3/status", STATUSES)],
    );
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    w.s.config(
        &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"testing_statuses": "Verify, Nowhere"}})
        .to_string(),
    );
    check(&w, common::ticketworld::T0);

    let asked = queries(&jira).join("\n");
    assert!(
        asked.contains(
            "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Verify\", \"Ready for QA\")) ORDER BY Rank ASC"
        ),
        "words and Settings' names, a name Jira has no status of left out: {asked}"
    );
    assert_ne!(
        row(&w, "API-1")["now"]["kind"],
        "theirs",
        "in testing: still yours"
    );
    assert_eq!(
        row(&w, "API-2")["now"]["kind"],
        "theirs",
        "a tester has it, not in testing"
    );
}

#[test]
fn without_a_testing_status_the_search_is_plain() {
    let jira = jira_with(&[ticket("API-3", "Add the void flag to orders")], &[]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    check(&w, common::ticketworld::T0);
    assert_eq!(
        queries(&jira)[0],
        "assignee = currentUser() ORDER BY Rank ASC"
    );
}
