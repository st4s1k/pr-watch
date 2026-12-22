use mockall::predicate::eq;
use prw_core::jira::ticket::{Ticket, TicketParent};
use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

#[test]
fn parent_edits_the_parent_field_and_reads_it_back() {
    let key = tk("PRJ-2");
    let parent = tk("PRJ-1");
    let expected = TicketFields::from(json!({"parent": {"key": "PRJ-1"}}));
    let mut board = MockTicketBoard::new();
    board
        .expect_edit_ticket()
        .with(eq(key.clone()), eq(expected))
        .times(1)
        .returning(|_, _| Ok(()));
    board
        .expect_read_ticket()
        .with(eq(key.clone()), eq(TicketScope::Parent))
        .times(1)
        .returning(|key, _| {
            Ok(Ticket {
                parent: Some(TicketParent {
                    key: tk("PRJ-1"),
                    summary: String::new(),
                }),
                ..Ticket::stub(key.clone())
            })
        });
    let said = Parent::reparent(&board, &key, &parent).unwrap();
    assert_eq!(said, "PRJ-2 parent: PRJ-1\n");
}
