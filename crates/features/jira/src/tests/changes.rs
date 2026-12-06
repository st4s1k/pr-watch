use prw_core::jira::metadata::{HistoryChange, HistoryEntry};
use prw_core::jira::ticket::{Person, Ticket, TicketStatus};
use prw_core::jira::Fail;
use prw_core::ticketboard::{BatchItem, MockTicketBoard, TicketScope};

use super::*;

fn board(updated: &'static str) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".into(),
            ..Person::default()
        })
    });
    board
        .expect_read_tickets()
        .withf(|_, scope| *scope == TicketScope::Changes)
        .returning(move |_, _| {
            vec![
                BatchItem {
                    key: "PRJ-1".into(),
                    result: Ok(Ticket {
                        key: "PRJ-1".into(),
                        updated: updated.into(),
                        summary: "A story".into(),
                        status: TicketStatus {
                            name: "In Progress".into(),
                            ..TicketStatus::default()
                        },
                        ..Ticket::default()
                    }),
                },
                BatchItem {
                    key: "PRJ-2".into(),
                    result: Err(Fail::Failed {
                        status: Some(404),
                        line: "HTTP 404".into(),
                    }),
                },
            ]
        });
    board.expect_changelog().returning(|_| {
        Ok(vec![HistoryEntry {
            at: "2026-10-29T09:00:00.000+0000".into(),
            author: Person {
                account_id: "me".into(),
                ..Person::default()
            },
            items: vec![HistoryChange {
                field: "status".into(),
                from: Some("To Do".into()),
                to: Some("In Progress".into()),
            }],
        }])
    });
    board
        .expect_recent_comments()
        .returning(|_, _| Ok(Vec::new()));
    board
}

fn report(board: &MockTicketBoard, tickets: &Path, mark: bool) -> String {
    Changes {
        board,
        tickets,
        keys: vec!["PRJ-1".into(), "PRJ-2".into()],
        mark,
    }
    .report()
    .unwrap()
}

#[test]
fn a_ticket_is_changed_since_its_mark_only_when_jira_updated_it_later() {
    let tickets = std::env::temp_dir().join(format!("prw-changes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tickets);
    let first = report(&board("2026-10-28T10:00:00.000+0000"), &tickets, true);
    assert!(
        first.contains("CHANGED since ever (no baseline)"),
        "{first}"
    );
    assert!(
        first.contains("you  status: To Do -> In Progress"),
        "{first}"
    );
    assert!(first.contains("PRJ-2  not found or no access"), "{first}");
    let same = report(&board("2026-10-28T10:00:00.000+0000"), &tickets, false);
    assert!(
        same.contains("unchanged since 2026-10-28 10:00Z (last --mark)"),
        "{same}"
    );
    let later = report(&board("2026-10-29T10:00:00.000+0000"), &tickets, false);
    assert!(
        later.contains("CHANGED since 2026-10-28 10:00Z (last --mark)"),
        "{later}"
    );
    let _ = fs::remove_dir_all(tickets);
}
