use super::RestBoard;
use prw_core::ticketboard::TicketBoard;

#[test]
fn rest_board_check_login_does_not_build_http_client() {
    let board = RestBoard::with("https://example.test", "me@example.test", "secret");
    board.check_login().unwrap();
    assert!(!board.client_started());
}

#[test]
fn rest_board_testing_jql_quotes_status_names() {
    assert_eq!(
        RestBoard::testing_jql(&[]),
        "assignee = currentUser() ORDER BY Rank ASC"
    );
    assert_eq!(
        RestBoard::testing_jql(&["In Testing".into(), "Say \"hi\"".into()]),
        "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
    );
}
