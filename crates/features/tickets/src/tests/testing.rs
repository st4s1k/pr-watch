use std::fs;
use std::sync::{Arc, Mutex};

use prw_core::jira::metadata::StatusSpec;
use prw_core::jira::ticket::{IssueType, Person, Ticket, TicketList, TicketStatus};
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;

use super::*;
use crate::read::Read;
use prw_types::clock;
use prw_types::fresh_dir;

fn fetch_and_keep(state_dir: &StateDir, conn: &Db, board: &dyn TicketBoard) -> Testing {
    let (testing, put) = Testing::fetch(state_dir, &Testing::kept(conn), board, clock::now());
    if let Some(put) = put {
        Testing::keep(conn, &put);
    }
    testing
}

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
    let dir = fresh_dir("prw-testing-read");
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"tickets": {"testing_statuses": "Verify, Nowhere"}}).to_string(),
    )
    .unwrap();
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();

    let asked = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let asked_ref = Arc::clone(&asked);
    let mut board = board_at_site();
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
            account_id: "me-id".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board.expect_my_tickets().returning(move |statuses| {
        asked_ref.lock().unwrap().push(statuses.to_vec());
        Ok(TicketList {
            tickets: vec![
                Ticket {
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
                        account_id: "tess-id".parse().ok(),
                        display_name: "Tess".into(),
                        ..Person::default()
                    }),
                    ..Ticket::stub("PRJ-1".parse().unwrap())
                },
                Ticket {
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
                        account_id: "tess-id".parse().ok(),
                        display_name: "Tess".into(),
                        ..Person::default()
                    }),
                    ..Ticket::stub("PRJ-2".parse().unwrap())
                },
            ],
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .returning(|_| Ok(std::collections::HashMap::new()));

    let testing = fetch_and_keep(&state_dir, &conn, &board);
    let data = Read::fetch(&board, Arc::new(Value::Null), 1_762_074_000, &testing).unwrap();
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
    let dir = fresh_dir("prw-testing-plain");
    let state_dir = StateDir::new(&dir);
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();

    let mut board = board_at_site();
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
            account_id: "me-id".parse().ok(),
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

    let testing = fetch_and_keep(&state_dir, &conn, &board);
    Read::fetch(&board, Arc::new(Value::Null), 1_762_074_000, &testing).unwrap();
    assert_eq!(asked.lock().unwrap()[0], Vec::<String>::new());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn testing_is_not_deployed() {
    for yes in [
        ("Deployed on DEV", "indeterminate"),
        ("Verified on Stage", "indeterminate"),
        ("Closed", "done"),
    ] {
        assert!(Testing::deployed(yes.0, yes.1), "{yes:?}");
    }
    for no in [
        ("Testing", "indeterminate"),
        ("In Progress", "indeterminate"),
        ("To Do", "new"),
    ] {
        assert!(!Testing::deployed(no.0, no.1), "{no:?}");
    }
    assert!(
        Testing(Vec::new()).delivered("Testing"),
        "a row still counts a testing status as delivered"
    );
}

fn board_at_site() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board
}

fn failing_board() -> MockTicketBoard {
    let mut board = board_at_site();
    board.expect_all_statuses().returning(|| {
        Err(Fail::Failed {
            status: Some(503),
            line: "down".into(),
        })
    });
    board
}

#[test]
fn a_failed_read_never_uses_the_statuses_of_another_site() {
    let dir = fresh_dir("prw-testing-other-site");
    let state_dir = StateDir::new(&dir);
    let now = clock::now();
    let kept = json!({"site": "https://other.test", "at": now, "names": ["Ready for QA"]});

    let (testing, put) = Testing::fetch(&state_dir, &kept, &failing_board(), now);
    let _ = fs::remove_dir_all(&dir);

    assert!(testing.is_empty(), "{:?}", &*testing);
    assert!(put.is_none());
}

#[test]
fn a_failed_read_uses_old_statuses_of_the_same_site() {
    let dir = fresh_dir("prw-testing-same-site");
    let state_dir = StateDir::new(&dir);
    let now = clock::now();
    let kept =
        json!({"site": "https://j.test", "at": now - 2 * DAY, "names": ["To Do", "Ready for QA"]});

    let (testing, put) = Testing::fetch(&state_dir, &kept, &failing_board(), now);
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(&*testing, ["Ready for QA".to_string()]);
    assert!(put.is_none());
}

#[test]
fn a_failed_read_of_the_statuses_is_logged_with_its_failure() {
    let dir = fresh_dir("prw-testing-logged");
    let state_dir = StateDir::new(&dir);

    let (_, lines) = prw_core::log::captured(|| {
        Testing::fetch(&state_dir, &Value::Null, &failing_board(), clock::now())
    });
    let _ = fs::remove_dir_all(&dir);

    assert!(
        lines
            .iter()
            .any(|line| line.contains("statuses were not read") && line.contains("down")),
        "{lines:?}"
    );
}
