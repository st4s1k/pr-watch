use std::fs;
use std::sync::{Arc, Mutex};

use prw_core::jira::metadata::StatusSpec;
use prw_core::jira::ticket::{IssueType, Person, Ticket, TicketList, TicketStatus};
use prw_core::store;
use prw_core::ticketboard::MockTicketBoard;

use super::*;
use crate::read::Read;

#[test]
fn a_status_is_testing_by_its_words_or_by_settings() {
    let extra = vec!["Verify".to_string()];
    for yes in ["In Testing", "Ready for QA", "QA", "verify", " Verify "] {
        assert!(Testing(extra.clone()).named(yes), "{yes}");
    }
    for no in ["", "In Progress", "Aqaba", "Done"] {
        assert!(!Testing(extra.clone()).named(no), "{no}");
    }
}

#[test]
fn a_ticket_in_a_testing_status_stays_yours_with_a_tester_and_the_search_asks_for_it() {
    let dir = std::env::temp_dir().join(format!("prw-testing-read-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"tickets": {"testing_statuses": "Verify, Nowhere"}}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();

    let asked = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let asked_ref = Arc::clone(&asked);
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| {
        Ok(["To Do", "In Testing", "Verify", "Ready for QA", "Closed"]
            .into_iter()
            .map(|name| StatusSpec {
                name: name.into(),
                ..StatusSpec::default()
            })
            .collect())
    });
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".into(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |statuses| {
        asked_ref.lock().unwrap().push(statuses.to_vec());
        Ok(TicketList {
            tickets: vec![
                Ticket {
                    key: "PRJ-1".into(),
                    summary: "One".into(),
                    status: TicketStatus {
                        name: "Verify".into(),
                        category: "indeterminate".into(),
                    },
                    issue_type: IssueType {
                        name: "Story".into(),
                        subtask: false,
                    },
                    assignee: Some(Person {
                        account_id: "tess-id".into(),
                        display_name: "Tess".into(),
                        ..Person::default()
                    }),
                    ..Ticket::default()
                },
                Ticket {
                    key: "PRJ-2".into(),
                    summary: "Two".into(),
                    status: TicketStatus {
                        name: "In Review".into(),
                        category: "indeterminate".into(),
                    },
                    issue_type: IssueType {
                        name: "Story".into(),
                        subtask: false,
                    },
                    assignee: Some(Person {
                        account_id: "tess-id".into(),
                        display_name: "Tess".into(),
                        ..Person::default()
                    }),
                    ..Ticket::default()
                },
            ],
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));

    let testing = Testing::read(&state_dir, &mut conn, &board);
    let data = Read::fetch(&board, &Value::Null, 1_762_074_000, &testing).unwrap();
    assert_eq!(
        asked.lock().unwrap()[0],
        vec!["In Testing", "Verify", "Ready for QA"]
    );
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows[0]["mine"], json!(true));
    assert_eq!(rows[1]["mine"], json!(false));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn without_a_testing_status_the_search_is_plain() {
    let dir = std::env::temp_dir().join(format!("prw-testing-plain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();

    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| {
        Ok(["To Do", "Closed"]
            .into_iter()
            .map(|name| StatusSpec {
                name: name.into(),
                ..StatusSpec::default()
            })
            .collect())
    });
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".into(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    let asked = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let asked_ref = Arc::clone(&asked);
    board.expect_my_tickets().returning(move |statuses| {
        asked_ref.lock().unwrap().push(statuses.to_vec());
        Ok(TicketList::default())
    });

    let testing = Testing::read(&state_dir, &mut conn, &board);
    Read::fetch(&board, &Value::Null, 1_762_074_000, &testing).unwrap();
    assert_eq!(asked.lock().unwrap()[0], Vec::<String>::new());
    let _ = fs::remove_dir_all(&dir);
}
