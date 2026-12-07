use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use prw_core::jira::ticket::{Person, Sprint, Ticket, TicketStatus};
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store::{self, Connection};
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Left;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(name: &str) -> (StateDir, Connection) {
    let dir = std::env::temp_dir().join(format!(
        "prw-left-{}-{}-{name}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn board_returning(ticket: Ticket) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            ..Person::default()
        })
    });
    board
        .expect_read_ticket()
        .returning(move |_, _| Ok(ticket.clone()));
    board
}

#[test]
fn no_jira_or_yours_in_active_sprint_gives_no_stop() {
    let (state_dir, mut conn) = world("ok");
    Left::keep_sprint(
        &mut conn,
        &json!({"key": "PRJ-1", "sprint": {"name": "Sprint 5", "state": "active"}}),
    );
    assert_eq!(
        Left {
            state_dir: &state_dir,
            board: None
        }
        .stop(&conn, "PRJ-1"),
        None
    );

    let board = board_returning(Ticket {
        assignee: Some(Person {
            account_id: "me".parse().ok(),
            ..Person::default()
        }),
        status: TicketStatus {
            name: "In Progress".into(),
            category: "indeterminate".into(),
        },
        sprints: Some(vec![Sprint {
            name: "Sprint 5".into(),
            state: "active".into(),
            ..Sprint::default()
        }]),
        ..Ticket::stub("PRJ-1".parse().unwrap())
    });
    assert_eq!(
        Left {
            state_dir: &state_dir,
            board: Some(&board)
        }
        .stop(&conn, "PRJ-1"),
        None
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn reassigned_done_or_out_of_sprint_stops_with_why() {
    let (state_dir, mut conn) = world("stops");
    Left::keep_sprint(
        &mut conn,
        &json!({"key": "PRJ-1", "sprint": {"name": "Sprint 5", "state": "active"}}),
    );

    let reassigned = board_returning(Ticket {
        assignee: Some(Person {
            account_id: "other".parse().ok(),
            ..Person::default()
        }),
        status: TicketStatus {
            name: "In Progress".into(),
            category: "indeterminate".into(),
        },
        ..Ticket::stub("PRJ-1".parse().unwrap())
    });
    let line = Left {
        state_dir: &state_dir,
        board: Some(&reassigned),
    }
    .stop(&conn, "PRJ-1")
    .unwrap();
    assert!(line.contains("not yours in Jira any more"), "{line}");

    let done = board_returning(Ticket {
        assignee: Some(Person {
            account_id: "me".parse().ok(),
            ..Person::default()
        }),
        status: TicketStatus {
            name: "Closed".into(),
            category: "done".into(),
        },
        ..Ticket::stub("PRJ-1".parse().unwrap())
    });
    let line = Left {
        state_dir: &state_dir,
        board: Some(&done),
    }
    .stop(&conn, "PRJ-1")
    .unwrap();
    assert!(line.contains("Done in Jira"), "{line}");

    let out = board_returning(Ticket {
        assignee: Some(Person {
            account_id: "me".parse().ok(),
            ..Person::default()
        }),
        status: TicketStatus {
            name: "In Progress".into(),
            category: "indeterminate".into(),
        },
        sprints: Some(vec![Sprint {
            name: "Sprint 6".into(),
            state: "future".into(),
            ..Sprint::default()
        }]),
        ..Ticket::stub("PRJ-1".parse().unwrap())
    });
    let line = Left {
        state_dir: &state_dir,
        board: Some(&out),
    }
    .stop(&conn, "PRJ-1")
    .unwrap();
    assert!(line.contains("out of Sprint 5 in Jira"), "{line}");
    let _ = fs::remove_dir_all(&state_dir);
}
