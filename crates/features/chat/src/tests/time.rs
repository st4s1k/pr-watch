use super::*;

#[test]
fn a_chat_is_idle_after_thirty_minutes_and_not_before() {
    assert!(!idle_over(1000, 1000 + IDLE - 1));
    assert!(idle_over(1000, 1000 + IDLE));
}

#[test]
fn a_told_session_has_ten_minutes_to_answer() {
    assert!(!unanswered(1000, 1000 + NO_ANSWER - 1));
    assert!(unanswered(1000, 1000 + NO_ANSWER));
}
