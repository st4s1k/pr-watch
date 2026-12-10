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
        &json!({"key": key, "fields": {"status": {"name": status}}}),
        None,
        &[],
        false,
    )
    .unwrap()
}

#[test]
fn bug_in_pending_uses_any_type_sample_to_reach_ready_to_test() {
    let mut board = MockTicketBoard::new();
    board.expect_status_samples().returning(|_, issue_type, _| {
        if issue_type.is_empty() {
            Ok(vec![sample_ticket("PRJ-5990", "Deployed on DEV")])
        } else {
            Ok(vec![])
        }
    });
    board.expect_transitions().returning(|key| {
        assert_eq!(key.as_str(), "PRJ-5990");
        Ok(vec![transition("26", "Ready to Test")])
    });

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
    let mut board = MockTicketBoard::new();
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(vec![]));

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
