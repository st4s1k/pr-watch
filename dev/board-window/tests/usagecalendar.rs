use prw_dev::days::calendar_up;
use prw_dev::dayscale::DayScale;
use prw_dev::dayview::DayView;
use prw_dev::reader::usage::Usage;
use prw_dev::weekchart::WeekChart;
use serde_json::{json, Value};

#[test]
fn the_calendar_under_the_base_until_the_hour_it_climbs_to_it() {
    let up = calendar_up(0.0, 14.2857, 28.5714, 20.0);
    assert_eq!(up, json!(20.0));
    assert_eq!(
        DayView::calendar_under(&Usage::default(), &json!({"calendar_up": up})).as_deref(),
        Some("The calendar is under this day's start until 16:36.")
    );
    assert_eq!(calendar_up(0.0, 14.2857, 28.5714, 40.0), json!("never"));
    assert_eq!(
        DayView::calendar_under(&Usage::default(), &json!({"calendar_up": "never"})).as_deref(),
        Some("The calendar is under this day's start all day.")
    );
}

#[test]
fn no_line_when_the_calendar_starts_above() {
    assert_eq!(calendar_up(0.0, 14.2857, 28.5714, 10.0), Value::Null);
    assert_eq!(
        DayView::calendar_under(&Usage::default(), &json!({"calendar_up": null})),
        None
    );
}

#[test]
fn todays_legend_has_week_from_now_a_past_day_not() {
    let day = |today| json!({"today": today, "high": 5.0, "zig": [[1.0, 1.0], [2.0, 3.0]]});
    assert!(DayView::has_week_from_now(&day(true)));
    assert!(!DayView::has_week_from_now(&day(false)));
}

#[test]
fn daily_ladder_steps_across_seven_days_to_100() {
    let ladder = WeekChart::daily_ladder();
    assert_eq!(ladder.len(), 14);
    assert!((ladder[0][0] - 0.0).abs() < 1e-9);
    assert!((ladder[0][1] - 100.0 / 7.0).abs() < 1e-6);
    assert_eq!(ladder[13], [100.0, 100.0]);
    for d in 0..7usize {
        let a = ladder[d * 2];
        let b = ladder[d * 2 + 1];
        assert!(
            (a[1] - b[1]).abs() < 1e-9,
            "day {d} shelf is flat: {a:?} {b:?}"
        );
        if d > 0 {
            let prev = ladder[d * 2 - 1];
            assert!((a[0] - prev[0]).abs() < 1e-9, "vertical riser at day {d}");
            assert!(a[1] > prev[1], "day {d} steps upward");
        }
    }
}

#[test]
fn hundred_shows_only_once_the_day_reaches_it() {
    assert_eq!(DayScale::hundred(11.0, 5.0), None);
    assert_eq!(DayScale::hundred(95.0, 6.0), Some(5.0));
}
