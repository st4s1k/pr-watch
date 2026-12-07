use prw_core::jira::ticket::{Ticket, TicketStatus};
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;

use super::*;

fn searched(text: &str, issues: Vec<Ticket>) -> String {
    let mut board = MockTicketBoard::new();
    let want = text.to_string();
    board
        .expect_search_text()
        .withf(move |query, most| query == want && *most == MOST)
        .times(1)
        .returning(move |_, _| Ok(issues.clone()));
    Search {
        board: &board,
        text,
    }
    .found()
    .unwrap()
}

#[test]
fn a_search_with_no_match_says_no_ticket_holds_the_words() {
    let said = searched("OPR-068", vec![]);
    assert_eq!(said.trim(), r#"no ticket in Jira holds "OPR-068""#);
}

#[test]
fn search_formats_found_tickets_with_status_and_summary() {
    let said = searched(
        r#"a" OR key = "X\"#,
        vec![Ticket {
            status: TicketStatus {
                name: "Open".into(),
                ..TicketStatus::default()
            },
            summary: "Fix flag".into(),
            ..Ticket::stub("PRJ-1".parse::<TicketKey>().unwrap())
        }],
    );
    assert_eq!(said, "PRJ-1 · Open · Fix flag\n");
}
