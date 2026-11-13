use super::*;

#[test]
fn a_stay_is_late_after_two_hours_once_and_not_when_old() {
    assert!(!due(0, LATE_LIMIT - 1, None), "not yet");
    assert!(due(0, LATE_LIMIT, None));
    assert!(!due(0, LATE_LIMIT + 60, Some(0)), "this stay was reported");
    assert!(
        due(100, LATE_LIMIT + 100, Some(0)),
        "a later stay is a new one"
    );
    assert!(
        !due(0, LATE_LIMIT + LATE_STALE + 1, None),
        "an old stay is left alone"
    );
}
