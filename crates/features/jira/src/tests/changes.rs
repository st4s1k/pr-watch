use prw_core::jira::metadata::{HistoryChange, HistoryEntry};
use prw_core::jira::ticket::{Person, Ticket, TicketStatus};
use prw_core::jira::Fail;
use prw_core::ticketboard::{BatchItem, MockTicketBoard, TicketScope};
use prw_types::TicketKey;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn no_calls() -> MockTicketBoard {
    MockTicketBoard::new()
}

fn board_with(
    updated: &'static str,
    err_status: u16,
    err_line: &'static str,
    history: Vec<HistoryEntry>,
) -> MockTicketBoard {
    let mut board = no_calls();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            ..Person::default()
        })
    });
    board
        .expect_read_tickets()
        .withf(|_, scope| *scope == TicketScope::Changes)
        .returning(move |_, _| {
            vec![
                BatchItem {
                    key: tk("PRJ-1"),
                    result: Ok(Some(Ticket {
                        updated: updated.into(),
                        summary: "A story".into(),
                        status: TicketStatus {
                            name: "In Progress".into(),
                            ..TicketStatus::default()
                        },
                        ..Ticket::stub(tk("PRJ-1"))
                    })),
                },
                BatchItem {
                    key: tk("PRJ-2"),
                    result: Err(Fail::Failed {
                        status: Some(err_status),
                        line: err_line.into(),
                    }),
                },
            ]
        });
    board
        .expect_changelog()
        .returning(move |_| Ok(history.clone()));
    board
        .expect_recent_comments()
        .returning(|_, _| Ok(Vec::new()));
    board
}

fn board(updated: &'static str) -> MockTicketBoard {
    board_with(
        updated,
        404,
        "HTTP 404",
        vec![HistoryEntry {
            at: "2026-10-29T09:00:00.000+0000".into(),
            author: Person {
                account_id: "me".parse().ok(),
                ..Person::default()
            },
            items: vec![HistoryChange {
                field: "status".into(),
                from: Some("To Do".into()),
                to: Some("In Progress".into()),
            }],
        }],
    )
}

fn report(board: &MockTicketBoard, tickets: &Path, mark: bool) -> String {
    Changes {
        board,
        tickets,
        keys: vec![tk("PRJ-1"), tk("PRJ-2")],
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

fn cut_seen_file(name: &str) -> (PathBuf, String) {
    let tickets = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tickets);
    report(&board("2026-10-28T10:00:00.000+0000"), &tickets, true);
    let path = Changes::seen_file(&tickets);
    let whole = fs::read_to_string(&path).unwrap();
    let cut = whole[..whole.len() / 2].to_string();
    fs::write(&path, &cut).unwrap();
    (tickets, cut)
}

#[test]
fn a_seen_file_that_does_not_parse_stops_the_command_and_is_left_as_it_is() {
    let (tickets, cut) = cut_seen_file("prw-changes-cut-mark");
    let path = Changes::seen_file(&tickets);
    let answer = Changes {
        board: &board("2026-10-29T10:00:00.000+0000"),
        tickets: &tickets,
        keys: vec![tk("PRJ-1")],
        mark: true,
    }
    .report();
    let fail = answer.expect_err("a cut seen file must stop the command");
    assert!(
        fail.line.contains(&path.display().to_string()),
        "{}",
        fail.line
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), cut);
    let _ = fs::remove_dir_all(tickets);
}

#[test]
fn a_seen_file_that_does_not_parse_stops_the_command_without_mark_too() {
    let (tickets, _) = cut_seen_file("prw-changes-cut-read");
    let answer = Changes {
        board: &board("2026-10-29T10:00:00.000+0000"),
        tickets: &tickets,
        keys: vec![tk("PRJ-1")],
        mark: false,
    }
    .report();
    assert!(answer.is_err(), "{answer:?}");
    let _ = fs::remove_dir_all(tickets);
}

#[test]
fn a_seen_file_that_does_not_parse_costs_no_jira_request() {
    let (tickets, _) = cut_seen_file("prw-changes-cut-quiet");
    let answer = Changes {
        board: &no_calls(),
        tickets: &tickets,
        keys: vec![tk("PRJ-1")],
        mark: true,
    }
    .report();
    assert!(answer.is_err(), "{answer:?}");
    let _ = fs::remove_dir_all(tickets);
}

#[test]
fn changes_prints_utc_times_and_skips_403_keys() {
    let tickets = std::env::temp_dir().join(format!("prw-changes-utc-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tickets);
    let board = board_with(
        "2026-12-17T14:00:00.000+0200",
        403,
        "HTTP 403: forbidden",
        vec![
            HistoryEntry {
                at: "2026-12-17T14:00:00.000+0200".into(),
                author: Person {
                    account_id: "me".parse().ok(),
                    ..Person::default()
                },
                items: vec![HistoryChange {
                    field: "status".into(),
                    from: Some("To Do".into()),
                    to: Some("In Progress".into()),
                }],
            },
            HistoryEntry {
                at: "2026-12-17T15:30:00.000Z".into(),
                author: Person {
                    account_id: "me".parse().ok(),
                    ..Person::default()
                },
                items: vec![HistoryChange {
                    field: "status".into(),
                    from: Some("In Progress".into()),
                    to: Some("Done".into()),
                }],
            },
        ],
    );

    let out = report(&board, &tickets, false);
    assert!(
        out.contains("2026-12-17 12:00Z  you  status: To Do -> In Progress"),
        "{out}"
    );
    assert!(
        out.contains("2026-12-17 15:30Z  you  status: In Progress -> Done"),
        "{out}"
    );
    assert!(out.contains("PRJ-2  not found or no access"), "{out}");
    let _ = fs::remove_dir_all(tickets);
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::*;

    proptest! {
        #[test]
        fn two_texts_are_compared_line_by_line_without_stopping(
            before in Texts::new().samples(&["one\ntwo\n\nthree", "a\r\nb"]).strategy(),
            after in Texts::new().samples(&["one\n\nthree\nfour", "a\r\nc"]).strategy()
        ) {
            let _ = Changes::text_diff(&before, &after);
            prop_assert_eq!(Changes::text_diff(&before, &before), "");
        }
    }
}
