use super::*;

const WEEK: i64 = 7 * 86_400;

#[test]
fn the_line_starts_at_nothing_and_ends_at_the_budget() {
    assert!(budget_at(20.0, 0, WEEK, 0).abs() < 0.001);
    assert!((budget_at(20.0, 0, WEEK, WEEK) - 20.0).abs() < 0.001);
    // twice the calendar's pace, at first: a tenth of the week is a fifth of the budget
    let early = budget_at(20.0, 0, WEEK, WEEK / 10);
    assert!((early - 4.0).abs() < 0.2, "{early}");
    // then one day's head start over the calendar
    let mid = budget_at(20.0, 0, WEEK, WEEK / 2);
    assert!(
        (mid - 20.0 * (50.0 + 100.0 / 7.0) / 100.0).abs() < 0.1,
        "{mid}"
    );
}

#[test]
fn the_default_gap_is_the_climb_of_eight_hours() {
    assert_eq!(default_gap(20.0), 1.0);
    assert_eq!(default_gap(5.0), 0.2);
}

#[test]
fn the_line_reaches_a_need_at_the_first_moment_it_can() {
    let at = until_line(20.0, 0, WEEK, 4.0);
    assert!((budget_at(20.0, 0, WEEK, at) - 4.0).abs() < 0.01);
    assert!(budget_at(20.0, 0, WEEK, at - 60) < 4.0);
    assert_eq!(until_line(20.0, 0, WEEK, 50.0), WEEK, "never: the reset");
}

#[test]
fn a_limit_the_page_saved_as_text_is_a_number() {
    let found = Limits::of(
        &serde_json::json!({"week": "20", "window": null, "stop_week": 90, "resume": true, "gap": "x"}),
    );
    assert_eq!(
        (found.week, found.window, found.stop_week),
        (Some(20.0), None, Some(90.0))
    );
    assert!(found.resume && found.gap.is_none());
}
