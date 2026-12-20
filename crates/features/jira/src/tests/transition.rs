use mockall::predicate::eq;
use prw_core::jira::metadata::Transition as BoardTransition;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .with(eq(tk("PRJ-1")), eq(TicketScope::Status))
        .returning(|_, _| {
            Ok(Ticket::from_rest(
                &json!({"key": "PRJ-1", "fields": {"status": {"name": "To Do"}}}),
                None,
                &[],
                false,
            )
            .unwrap())
        });
    board.expect_transitions().returning(|_| {
        Ok(vec![BoardTransition {
            id: "31".into(),
            name: "Start".into(),
            to_name: "In Progress".into(),
            to_category: String::new(),
        }])
    });
    board
}

#[test]
fn a_move_sends_its_transition_id_once_and_listing_sends_none() {
    let listing = board();
    let listed = Transition {
        board: &listing,
        key: "PRJ-1",
    }
    .moves(None)
    .unwrap();
    assert_eq!(
        listed.0,
        "PRJ-1 status: To Do\n  31: Start -> In Progress\n"
    );
    let mut moving = board();
    moving
        .expect_move_ticket()
        .with(eq(tk("PRJ-1")), eq("31"))
        .times(1)
        .returning(|_, _| Ok(()));
    let moved = Transition {
        board: &moving,
        key: "PRJ-1",
    }
    .moves(Some("31"))
    .unwrap();
    assert!(moved.0.starts_with("applied 204\n"), "{}", moved.0);
}
