use super::*;

const HOUR: i64 = 3600;

#[test]
fn a_stay_reminds_once_after_its_hours_and_never_when_stale() {
    assert_eq!(due(0, 4 * HOUR - 1, 4, None), None, "not yet");
    assert_eq!(due(0, 4 * HOUR, 4, None), Some(4));
    assert_eq!(due(0, 5 * HOUR + 60, 4, None), Some(5), "whole hours");
    assert_eq!(due(0, 5 * HOUR, 4, Some(0)), None, "this stay was told");
    assert_eq!(
        due(100, 5 * HOUR + 100, 4, Some(0)),
        Some(5),
        "a later stay is a new one"
    );
    assert_eq!(
        due(0, 4 * HOUR + STALE + 1, 4, None),
        None,
        "a stay of months stays quiet"
    );
}
