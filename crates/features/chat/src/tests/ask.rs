use super::*;

#[test]
fn a_told_session_has_ten_minutes_to_answer() {
    assert!(!Ask::unanswered(1000, 1000 + NO_ANSWER - 1));
    assert!(Ask::unanswered(1000, 1000 + NO_ANSWER));
}
