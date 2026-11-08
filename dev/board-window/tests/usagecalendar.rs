// The Day view's line about a calendar that starts under the day's base, today's legend mark, the Week chart's piece for
// today and the 100 % line's height. Pure functions on made-up numbers.
use prw_dev::dayscale::hundred;
use prw_dev::dayview::{calendar_under, has_week_from_now};
use prw_dev::days::calendar_up;
use prw_dev::reader::usage::Usage;
use prw_dev::weekchart::allowed_piece;
use serde_json::{json, Value};

#[test]
fn the_calendar_under_the_base_until_the_hour_it_climbs_to_it() {
    // the week starts at 0 and the day at 14.2857 with 20 % used: the calendar (14.2857 there) reaches 20 at x = 20
    let up = calendar_up(0.0, 14.2857, 28.5714, 20.0);
    assert_eq!(up, json!(20.0));
    assert_eq!(calendar_under(&json!({"calendar_up": up})).as_deref(), Some("The calendar is under this day's start until 16:36."));
    assert_eq!(calendar_up(0.0, 14.2857, 28.5714, 40.0), json!("never"));
    assert_eq!(calendar_under(&json!({"calendar_up": "never"})).as_deref(), Some("The calendar is under this day's start all day."));
}

#[test]
fn no_line_when_the_calendar_starts_above() {
    assert_eq!(calendar_up(0.0, 14.2857, 28.5714, 10.0), Value::Null);
    assert_eq!(calendar_under(&json!({"calendar_up": null})), None);
}

#[test]
fn todays_legend_has_week_from_now_a_past_day_not() {
    let day = |today| json!({"today": today, "high": 5.0, "zig": [[1.0, 1.0], [2.0, 3.0]]});
    assert!(has_week_from_now(&day(true)));
    assert!(!has_week_from_now(&day(false)));
}

fn with_days(days: Value) -> Usage {
    Usage { chart: json!({ "days": days }), ..Usage::default() }
}

#[test]
fn the_week_allows_piece_11_to_25_8() {
    let day = json!({"today": true, "base": 11.0, "allowed": [[14.2857, 0.0], [28.5714, 14.8333]]});
    let [a, b] = allowed_piece(&with_days(json!([day]))).unwrap();
    assert_eq!((a[1], (b[1] * 10.0).round() / 10.0), (11.0, 25.8));
    assert_eq!((a[0], b[0]), (14.2857, 28.5714));
}

#[test]
fn a_past_day_has_no_piece() {
    let day = json!({"today": false, "base": 11.0, "allowed": [[0.0, 0.0], [14.0, 14.8]]});
    assert_eq!(allowed_piece(&with_days(json!([day]))), None);
}

#[test]
fn hundred_sits_at_the_top_edge_until_the_day_reaches_it() {
    assert_eq!(hundred(11.0, 5.0), 5.2);
    assert_eq!(hundred(95.0, 6.0), 5.0);
}
