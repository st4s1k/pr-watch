use mockall::predicate::eq;
use prw_core::jira::metadata::Transition;
use prw_core::jira::ticket::{Ticket, TicketStatus};
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::UnblockPress;

fn key() -> TicketKey {
    "PRJ-1".parse().unwrap()
}

fn board_in(status: &str) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    let status = status.to_string();
    board.expect_read_ticket().returning(move |key, _| {
        let mut ticket = Ticket::stub(key.clone());
        ticket.status = TicketStatus {
            name: status.clone(),
            category: "indeterminate".into(),
        };
        Ok(ticket)
    });
    board
}

#[test]
fn unblock_clears_flagged_and_moves_a_blocked_ticket_to_to_do() {
    let mut board = board_in("Blocked");
    board
        .expect_clear_flagged()
        .with(eq(key()))
        .times(1)
        .returning(|_| Ok(()));
    board.expect_transitions().returning(|_| {
        Ok(vec![Transition {
            id: "11".into(),
            name: "Reopen".into(),
            to_name: "To Do".into(),
            to_category: "new".into(),
        }])
    });
    board
        .expect_move_ticket()
        .withf(|_, id| id == "11")
        .times(1)
        .returning(|_, _| Ok(()));
    board.expect_site().returning(|| "https://j.test".into());
    let said = UnblockPress {
        board: Some(&board),
    }
    .run("PRJ-1")
    .unwrap();
    assert_eq!(said, "Moved to To Do");
}

#[test]
fn unblock_only_clears_flagged_on_a_ticket_that_is_not_in_blocked() {
    let mut board = board_in("In Progress");
    board.expect_clear_flagged().times(1).returning(|_| Ok(()));
    board.expect_move_ticket().never();
    let said = UnblockPress {
        board: Some(&board),
    }
    .run("PRJ-1")
    .unwrap();
    assert_eq!(said, "PRJ-1: Flagged cleared in Jira");
}

#[test]
fn unblock_without_jira_is_refused() {
    assert!(UnblockPress { board: None }.run("PRJ-1").is_err());
}

#[test]
fn start_clears_flagged_only_when_no_blocker_is_open() {
    let mut board = board_in("Blocked");
    board
        .expect_clear_flagged()
        .with(eq(key()))
        .times(1)
        .returning(|_| Ok(()));
    let press = UnblockPress {
        board: Some(&board),
    };
    let free = json!({"key": "PRJ-1", "flagged": true, "blockedBy": []});
    assert!(press.unflag_free(&free).is_some());
    let blocked = json!({"key": "PRJ-2", "flagged": true, "blockedBy": [{"key": "PRJ-9"}]});
    assert!(press.unflag_free(&blocked).is_none());
    let plain = json!({"key": "PRJ-3", "flagged": false, "blockedBy": []});
    assert!(press.unflag_free(&plain).is_none());
}

#[test]
fn plan_by_itself_clears_flagged_only_for_a_released_ticket() {
    let mut board = board_in("Blocked");
    board
        .expect_clear_flagged()
        .with(eq(key()))
        .times(1)
        .returning(|_| Ok(()));
    let press = UnblockPress {
        board: Some(&board),
    };
    let rows = [
        json!({"key": "PRJ-1", "flagged": true}),
        json!({"key": "PRJ-2", "flagged": true}),
    ];
    let rows: Vec<&serde_json::Value> = rows.iter().collect();
    let released: std::collections::HashSet<String> = ["PRJ-1".to_string()].into();
    assert_eq!(press.unflag_released(&rows, &released).len(), 1);
    assert_eq!(
        press.unflag_released(&rows, &std::collections::HashSet::new()),
        Vec::<String>::new()
    );
}
