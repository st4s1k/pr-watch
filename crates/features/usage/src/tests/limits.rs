use super::*;

const WEEK: i64 = 7 * 86_400;

#[test]
fn the_line_starts_at_nothing_and_ends_at_the_budget() {
    assert!(budget_at(20.0, 0, WEEK, 0).abs() < 0.001);
    assert!((budget_at(20.0, 0, WEEK, WEEK) - 20.0).abs() < 0.001);
    let early = budget_at(20.0, 0, WEEK, WEEK / 10);
    assert!((early - 4.0).abs() < 0.2, "{early}");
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
    let reaches = |need: f64| first(|at| budget_at(20.0, 0, WEEK, at) >= need, 0, WEEK);
    let at = reaches(4.0).unwrap();
    assert!((budget_at(20.0, 0, WEEK, at) - 4.0).abs() < 0.01);
    assert!(budget_at(20.0, 0, WEEK, at - 60) < 4.0);
    assert_eq!(reaches(50.0), None, "never: no moment before the reset");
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

#[test]
fn mode_parses_keys_and_legacy_aliases_and_defaults_to_whole() {
    assert_eq!(Mode::of("whole"), Some(Mode::Whole));
    assert_eq!(Mode::of("workdays"), Some(Mode::Workdays));
    assert_eq!(Mode::of("calendar"), Some(Mode::Calendar));
    assert_eq!(Mode::of("share"), Some(Mode::Workdays));
    assert_eq!(Mode::of("budget"), Some(Mode::Calendar));
    assert_eq!(Limits::of(&serde_json::json!({})).mode, Mode::Whole);
    assert_eq!(
        Limits::of(&serde_json::json!({"mode": "nonsense"})).mode,
        Mode::Whole
    );
}

#[test]
fn softmin_and_pause_cal_match_board_curve_and_follow_line() {
    assert!((Limits::softmin_of(10.0, 20.0, 0.0) - 10.0).abs() < 1e-9);
    let soft = Limits::softmin_of(10.0, 10.0, 1.0);
    assert!(soft < 10.0 && soft > 9.0, "{soft}");

    let limits = Limits {
        mode: Mode::Calendar,
        points: 10.0,
        pause_start: 2.0,
        corner: 1.0,
        ..Limits::default()
    };
    assert!(limits.pause_cal(0.0, 0, None, 0.0) < 0.01);
    let mid = limits.pause_cal(50.0, 0, None, 0.0);
    assert!((mid - 60.0).abs() < 0.1, "{mid}");
    let dropped = limits.pause_cal(50.0, 0, None, 5.0);
    assert!((dropped - 55.0).abs() < 0.1, "{dropped}");

    let follow = Limits {
        mode: Mode::Calendar,
        follow_line: true,
        ..Limits::default()
    };
    let line = follow.pause_cal(60.0, 0, Some([20.0, 40.0]), 0.0);
    assert!((line - 70.0).abs() < 0.001, "{line}");
}

#[test]
fn spend_now_slopes_linearly_over_twelve_hours_after_end() {
    let limits = Limits {
        mode: Mode::Calendar,
        points: 5.0,
        spend: 12.0,
        spend_at: Some(1_000),
        spend_end: Some(2_000),
        ..Limits::default()
    };
    assert_eq!(limits.spend_now(1_500), 12.0);
    assert_eq!(limits.spend_now(2_000), 12.0);
    assert!((limits.spend_now(2_000 + Limits::SLOPE_SECS / 2) - 6.0).abs() < 0.01);
    assert_eq!(limits.spend_now(2_000 + Limits::SLOPE_SECS), 0.0);
    assert!((limits.effective_points(2_000 + Limits::SLOPE_SECS / 2) - 11.0).abs() < 0.01);

    let follow = Limits {
        follow_line: true,
        ..limits
    };
    assert_eq!(follow.effective_points(1_500), 5.0);
}

#[test]
fn workdays_kept_counts_weekdays_before_reset_and_until_pause_finds_catchup() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let monday_noon = 1_793_620_800;
    let next_monday = monday_noon + 7 * 86_400 - 12 * 3600;
    let limits = Limits {
        mode: Mode::Workdays,
        keep_day: 8.0,
        ..Limits::default()
    };
    let days = Limits::workdays_left(monday_noon, next_monday);
    assert!((days - 5.0).abs() < 0.01, "{days}");
    assert!((limits.workdays_kept(monday_noon, next_monday) - 40.0).abs() < 0.01);

    let cal = Limits {
        mode: Mode::Calendar,
        points: 10.0,
        pause_start: 2.0,
        corner: 1.0,
        ..Limits::default()
    };
    let start = 0;
    let reset = WEEK;
    let until = cal.until_pause(start, reset, 45.0, start, None, 0.0);
    assert!(until > start && until <= reset - i64::from(LAST_HOURS) * 3600);
}

#[test]
fn defaults_use_preferred_pace_gate_values_without_changing_legacy_budget() {
    for limits in [Limits::default(), Limits::of(&serde_json::json!({}))] {
        assert_eq!(limits.points, 0.0);
        assert_eq!(limits.spend, 0.0);
        assert_eq!(limits.pause_start, 10.0);
        assert_eq!(limits.corner, 5.0);
        assert_eq!(limits.pace_gap(), 0.0);
    }
    assert_eq!(default_gap(20.0), 1.0);
    assert!((budget_at(20.0, 0, WEEK, WEEK / 10) - 4.0).abs() < 0.2);
}

#[test]
fn follow_line_pause_cal_never_extrapolates_below_anchor() {
    let follow = Limits {
        mode: Mode::Calendar,
        follow_line: true,
        ..Limits::default()
    };
    let before = follow.pause_cal(10.0, 0, Some([40.0, 20.0]), 0.0);
    assert!((before - 20.0).abs() < 1e-6, "got {before}");
    let after = follow.pause_cal(70.0, 0, Some([40.0, 20.0]), 0.0);
    assert!((after - 60.0).abs() < 1e-6, "got {after}");
}

#[test]
fn follow_anchor_reanchors_after_post_midnight_refills_and_keeps_monotonic_midnight() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let start = 1_793_491_200;
    let reset = start + WEEK;
    let midnight = start + 2 * DAY;
    let now = midnight + 6 * 3600;

    let with_drop_snap = [
        Snap {
            at: midnight - 900,
            total: 67.0,
            prwatch: 20.0,
        },
        Snap {
            at: midnight + 3600,
            total: 19.0,
            prwatch: 5.0,
        },
        Snap {
            at: midnight + 7200,
            total: 22.0,
            prwatch: 6.0,
        },
    ];
    let reanchored = follow_anchor(start, reset, now, &with_drop_snap, 22.0);
    assert!(
        (reanchored[0] - calendar_pct(start, reset, midnight + 3600)).abs() < 1e-6,
        "{reanchored:?}"
    );
    assert_eq!(reanchored[1], 19.0);

    let pre_only = [Snap {
        at: midnight - 900,
        total: 67.0,
        prwatch: 20.0,
    }];
    let live_refill = follow_anchor(start, reset, now, &pre_only, 19.0);
    assert!(
        (live_refill[0] - calendar_pct(start, reset, now)).abs() < 1e-6,
        "{live_refill:?}"
    );
    assert_eq!(live_refill[1], 19.0);

    let monotonic = [
        Snap {
            at: midnight - 900,
            total: 67.0,
            prwatch: 20.0,
        },
        Snap {
            at: midnight + 3600,
            total: 72.0,
            prwatch: 22.0,
        },
    ];
    let kept = follow_anchor(start, reset, now, &monotonic, 75.0);
    assert!(
        (kept[0] - calendar_pct(start, reset, midnight - 900)).abs() < 1e-6,
        "{kept:?}"
    );
    assert_eq!(kept[1], 67.0);
}
