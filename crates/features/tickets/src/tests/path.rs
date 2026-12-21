use super::*;
use prw_core::jira::ticket::Ticket as BoardTicket;
use prw_core::ticketboard::MockTicketBoard;
use serde_json::json;

fn transition(id: &str, to_name: &str) -> Transition {
    Transition {
        id: id.into(),
        name: to_name.into(),
        to_name: to_name.into(),
        to_category: "indeterminate".into(),
    }
}

fn sample_ticket(key: &str, status: &str) -> BoardTicket {
    BoardTicket::from_rest(
        json!({"key": key, "fields": {"status": {"name": status}}}),
        None,
        &[],
        false,
    )
    .unwrap()
}

fn board(
    samples: impl Fn(&str, &[String]) -> Vec<BoardTicket> + Send + 'static,
    offered: impl Fn(&str) -> Vec<Transition> + Send + 'static,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_status_samples()
        .returning(move |_, issue_type, statuses| Ok(samples(issue_type, statuses)));
    board
        .expect_transitions()
        .returning(move |key| Ok(offered(key.as_str())));
    board
}

#[test]
fn bug_in_pending_uses_any_type_sample_to_reach_ready_to_test() {
    let board = board(
        |issue_type, _| {
            if issue_type.is_empty() {
                vec![sample_ticket("PRJ-8217", "Deployed on DEV")]
            } else {
                vec![]
            }
        },
        |key| {
            assert_eq!(key, "PRJ-8217");
            vec![transition("26", "Ready to Test")]
        },
    );

    let transitions = Transitions {
        board: &board,
        project: "PRJ",
        kind: "Bug",
    };
    let route = transitions
        .shortest(
            "Pending",
            &[transition("11", "Deployed on DEV")],
            "Ready to Test",
        )
        .unwrap();
    assert_eq!(
        route,
        Some(vec!["Deployed on DEV".into(), "Ready to Test".into()])
    );
}

#[test]
fn no_sample_of_any_type_gives_none() {
    let board = board(|_, _| vec![], |_| vec![]);

    let transitions = Transitions {
        board: &board,
        project: "PRJ",
        kind: "Bug",
    };
    let route = transitions
        .shortest(
            "Pending",
            &[transition("11", "Deployed on DEV")],
            "Ready to Test",
        )
        .unwrap();
    assert_eq!(route, None);
}

fn crowded_board(kind_with_review: &'static str) -> MockTicketBoard {
    board(
        move |issue_type, statuses| match statuses {
            [alone] if alone == "In Review" && issue_type == kind_with_review => {
                vec![sample_ticket("PRJ-402", "In Review")]
            }
            [alone] if alone == "In Review" => vec![],
            _ => vec![
                sample_ticket("PRJ-301", "In Analysis"),
                sample_ticket("PRJ-302", "In Analysis"),
            ],
        },
        |key| match key {
            "PRJ-402" => vec![transition("26", "Ready to Test")],
            _ => vec![],
        },
    )
}

fn route_from_open(board: &MockTicketBoard, kind: &str) -> Option<Vec<String>> {
    Transitions {
        board,
        project: "PRJ",
        kind,
    }
    .shortest(
        "Open",
        &[
            transition("11", "In Analysis"),
            transition("12", "In Review"),
        ],
        "Ready to Test",
    )
    .unwrap()
}

#[test]
fn a_status_crowded_out_of_the_first_page_is_asked_alone() {
    let board = crowded_board("");

    assert_eq!(
        route_from_open(&board, ""),
        Some(vec!["In Review".into(), "Ready to Test".into()])
    );
}

#[test]
fn a_status_with_no_ticket_of_the_type_is_asked_for_any_type() {
    let board = crowded_board("");

    assert_eq!(
        route_from_open(&board, "Bug"),
        Some(vec!["In Review".into(), "Ready to Test".into()])
    );
}

#[test]
fn a_status_with_no_ticket_at_all_ends_the_search() {
    let asks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&asks);
    let board = board(
        move |issue_type, statuses| {
            seen.lock()
                .unwrap()
                .push((issue_type.to_string(), statuses.to_vec()));
            if statuses.iter().any(|one| one == "In Analysis") {
                vec![sample_ticket("PRJ-301", "In Analysis")]
            } else {
                vec![]
            }
        },
        |_| vec![],
    );

    assert_eq!(route_from_open(&board, "Bug"), None);
    let naming_review = asks
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, statuses)| statuses.iter().any(|one| one == "In Review"))
        .count();
    assert!(naming_review <= 3, "{naming_review} asks named In Review");
}
