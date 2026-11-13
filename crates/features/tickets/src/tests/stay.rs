use super::*;

#[test]
fn a_session_stays_open_the_stay_open_time_after_the_merge() {
    assert!(!stayed(1000, 30, 1000 + 30 * 60 - 1), "not yet");
    assert!(stayed(1000, 30, 1000 + 30 * 60));
    assert!(stayed(1000, 0, 1000), "0 minutes: at once");
}

#[test]
fn only_a_ticket_nobody_owes_a_word_is_settled() {
    assert!(settled("done", true) && settled("done", false));
    assert!(settled("finishing", false), "Finish in Jira off");
    assert!(!settled("finishing", true), "the session owes done");
    assert!(!settled("pr", false), "an open PR keeps its session");
}
