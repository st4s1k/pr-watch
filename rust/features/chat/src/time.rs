//! The chat's clocks: a chat idle for 30 minutes ends its session, and a session that was told something has 10
//! minutes to answer before the thread says it has not.

/// Seconds with no message either side before a chat's session ends.
pub const IDLE: i64 = 30 * 60;
/// Seconds a told session has to answer.
pub const NO_ANSWER: i64 = 10 * 60;

/// Whether a chat whose last message was at `last` has been idle long enough at `now`.
pub fn idle_over(last: i64, now: i64) -> bool {
    now - last >= IDLE
}

/// Whether a message sent at `sent` has sat unanswered long enough at `now`.
pub fn unanswered(sent: i64, now: i64) -> bool {
    now - sent >= NO_ANSWER
}

#[cfg(test)]
mod tests {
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
}
