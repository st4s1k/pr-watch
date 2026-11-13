use super::*;

fn last() -> Reading {
    Reading {
        week: 30.0,
        week_reset: 1_000_000,
        window: Some(10.0),
        window_reset: Some(100_000),
        kind: None,
        at: 90_000,
        estimated: false,
    }
}

#[test]
fn an_estimate_grows_a_period_by_the_units_since_over_the_units_a_percent_costs() {
    let found = estimate(&last(), 95_000, [Some(100.0), Some(100.0)], |since| {
        assert_eq!(since, 90_000);
        500.0
    });
    assert!(found.estimated);
    assert_eq!((found.week, found.window), (35.0, Some(15.0)));
    let capped = estimate(&last(), 95_000, [Some(1.0), None], |_| 1000.0);
    assert_eq!((capped.week, capped.window), (100.0, Some(10.0)));
}

#[test]
fn a_period_that_reset_since_starts_again_from_nothing() {
    let found = estimate(&last(), 100_500, [Some(100.0), Some(100.0)], |since| {
        if since == 100_000 {
            200.0
        } else {
            9_999.0
        }
    });
    assert_eq!((found.window, found.window_reset), (Some(2.0), None));
    assert_eq!(found.week, 100.0);
    let week_over = estimate(&last(), 1_000_500, [Some(100.0), None], |since| {
        assert_eq!(since, 1_000_000);
        300.0
    });
    assert_eq!(week_over.week, 3.0);
    assert_eq!(week_over.week_reset, 1_000_000 + 7 * 86_400);
}

#[test]
fn a_plan_with_no_window_grows_only_its_week() {
    let ultra = Reading {
        window: None,
        window_reset: None,
        kind: Some("ultra".into()),
        ..last()
    };
    let found = estimate(&ultra, 95_000, [Some(100.0), Some(100.0)], |_| 500.0);
    assert_eq!(
        (found.week, found.window, found.window_reset),
        (35.0, None, None)
    );
}
