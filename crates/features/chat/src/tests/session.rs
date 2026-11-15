use super::*;

#[test]
fn a_chat_is_idle_after_thirty_minutes_and_not_before() {
    assert!(!ChatSession::idle_over(1000, 1000 + IDLE - 1));
    assert!(ChatSession::idle_over(1000, 1000 + IDLE));
}
