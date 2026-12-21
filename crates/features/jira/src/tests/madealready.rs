use mockall::predicate::eq;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn yours(key: &str, summary: &str, parent: Option<&str>) -> Ticket {
    let mut fields = json!({"summary": summary});
    if let Some(parent) = parent {
        fields["parent"] = json!({"key": parent});
    }
    Ticket::from_rest(json!({"key": key, "fields": fields}), None, &[], false).unwrap()
}

fn answering(parent: Option<TicketKey>, answer: Result<Vec<Ticket>, Fail>) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(parent))
        .times(1)
        .return_once(move |_, _| answer);
    board
}

fn listing(parent: Option<TicketKey>, found: Vec<Ticket>) -> MockTicketBoard {
    answering(parent, Ok(found))
}

#[test]
fn a_ticket_with_the_same_summary_under_the_same_parent_is_found() {
    let board = listing(
        Some(tk("PRJ-100")),
        vec![
            yours("PRJ-7", "Another task", Some("PRJ-100")),
            yours("PRJ-8", "A task", Some("PRJ-100")),
        ],
    );

    let found = MadeAlready::new(&board).find("PRJ", Some(&tk("PRJ-100")), "A task");

    assert_eq!(found.unwrap(), Some(tk("PRJ-8")));
}

#[test]
fn a_ticket_with_the_same_summary_under_another_parent_is_not_found() {
    let board = listing(
        Some(tk("PRJ-7")),
        vec![yours("PRJ-8", "A task", Some("PRJ-100"))],
    );

    let found = MadeAlready::new(&board).find("PRJ", Some(&tk("PRJ-7")), "A task");

    assert_eq!(found.unwrap(), None);
}

#[test]
fn with_no_parent_a_ticket_of_the_project_with_the_same_summary_is_found() {
    let board = listing(None, vec![yours("PRJ-8", "A task", Some("PRJ-100"))]);

    let found = MadeAlready::new(&board).find("PRJ", None, "A task");

    assert_eq!(found.unwrap(), Some(tk("PRJ-8")));
}

#[test]
fn a_look_jira_does_not_answer_is_a_failure() {
    let board = answering(
        None,
        Err(Fail::Failed {
            status: None,
            line: "no answer".into(),
        }),
    );

    let found = MadeAlready::new(&board).find("PRJ", None, "A task");

    assert!(found.is_err());
}
