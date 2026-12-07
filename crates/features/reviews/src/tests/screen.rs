use super::*;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;

#[test]
fn the_lines_on_a_sessions_screen_are_read_and_a_screen_that_cannot_be_read_has_none() {
    let mut sessions = MockSessions::new();
    let review_id: prw_types::SessionId = "orders-301-review".parse().unwrap();
    sessions
        .expect_screen()
        .with(mockall::predicate::eq(review_id))
        .returning(|_| Ok(serde_json::json!({"lines": ["⏺ Reading", "API Error: 529"]})));
    sessions
        .expect_screen()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let screen = Screen::of(&sessions);
    assert_eq!(
        screen.lines("orders-301-review"),
        ["⏺ Reading", "API Error: 529"]
    );
    assert_eq!(screen.lines("gone"), Vec::<String>::new());
}
