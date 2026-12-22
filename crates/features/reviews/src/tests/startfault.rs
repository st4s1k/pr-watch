use super::*;

const NINE_MINUTES: i64 = 540;
const ELEVEN_MINUTES: i64 = 660;

fn fault(since: i64, told: Option<i64>) -> StartFault {
    StartFault { since, told }
}

#[test]
fn a_failing_start_is_told_after_ten_minutes_once() {
    assert!(!fault(0, None).is_due(NINE_MINUTES));
    assert!(fault(0, None).is_due(ELEVEN_MINUTES));
    assert!(!fault(0, Some(0)).is_due(ELEVEN_MINUTES), "told already");
    assert!(
        fault(1000, Some(0)).is_due(1000 + ELEVEN_MINUTES),
        "a newer pass"
    );
}

#[test]
fn a_fault_stands_only_for_the_pass_it_was_told_of() {
    assert!(!fault(1000, None).stands());
    assert!(fault(1000, Some(1000)).stands());
    assert!(!fault(1000, Some(0)).stands(), "a newer pass");
}
