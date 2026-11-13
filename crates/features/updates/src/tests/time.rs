use super::*;

#[test]
fn the_look_is_due_by_its_interval_and_a_failed_one_sooner() {
    assert!(!due(0, None, false, 100), "off is off");
    assert!(due(21_600, None, false, 100), "never looked");
    assert!(!due(21_600, Some(0), false, 21_599));
    assert!(due(21_600, Some(0), false, 21_600));
    assert!(!due(21_600, Some(0), true, RETRY - 1));
    assert!(
        due(21_600, Some(0), true, RETRY),
        "a failed look comes back after 30 min"
    );
    assert!(
        due(600, Some(0), true, 600),
        "a short interval is not made longer"
    );
}

#[test]
fn the_quick_look_is_due_every_five_minutes_and_after_a_sleep() {
    assert!(quick_due(21_600, None, 0), "none yet");
    assert!(!quick_due(21_600, Some(299.0), 0));
    assert!(quick_due(21_600, Some(300.0), 0));
    assert!(quick_due(21_600, Some(10.0), 120), "the Mac slept since");
    assert!(!quick_due(0, None, 0), "off with the full look");
    assert!(!quick_due(0, Some(900.0), 900));
}

#[test]
fn a_release_is_tried_once_and_a_failure_that_may_pass_comes_again_after_the_retry() {
    assert_eq!(window(false, None, 5), Window::Open);
    assert_eq!(window(true, None, 5), Window::Spent);
    assert_eq!(
        window(true, Some(0), 5),
        Window::Spent,
        "answered beats a retry"
    );
    assert_eq!(
        window(false, Some(100), 100 + 600),
        Window::Waits(RETRY - 600)
    );
    assert_eq!(window(false, Some(100), 100 + RETRY), Window::Open);
}

#[test]
fn the_hours_outside_working_hours_are_after_hours() {
    let day = 1_761_825_600; // 2026-10-30T12:00:00Z
    assert!(!after_hours(None, day), "no hours: always working");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    assert!(!after_hours(Some((9 * 60, 17 * 60)), day));
    assert!(after_hours(Some((13 * 60, 17 * 60)), day));
}
