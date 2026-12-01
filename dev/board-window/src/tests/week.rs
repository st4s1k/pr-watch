use super::*;
use num_traits::ToPrimitive;

#[test]
fn an_x_reads_as_the_day_and_time() {
    assert_eq!(WeekAxis::when(0.0), "Mon 07:00");
    assert_eq!(WeekAxis::when(42.27), "Thu 06:01");
    assert_eq!(WeekAxis::when(100.0), "Mon 07:00");
}

#[test]
fn a_day_of_the_week_reads_as_its_date() {
    assert_eq!(WeekAxis::date("2026-10-26T07:00:00", 0), "Mon 26 Oct");
    assert_eq!(WeekAxis::date("2026-10-26T07:00:00", 2), "Wed 28 Oct");
    assert_eq!(WeekAxis::date("2026-10-26T07:00:00", 6), "Sun 1 Nov");
    assert_eq!(WeekAxis::hour(0), "07");
    assert_eq!(WeekAxis::hour(18), "01");
}

#[test]
fn a_moment_is_an_x() {
    let start = "2026-10-26T05:00:00.503343+00:00";
    let ms = Clock::iso(start, &TimeZone::system())
        .unwrap()
        .to_f64()
        .unwrap_or_default();
    assert_eq!(WeekAxis::x_at(ms, start), Some(0.0));
    let day = 24.0 * 3600.0 * 1000.0;
    assert!((WeekAxis::x_at(ms + day, start).unwrap() - 100.0 / 7.0).abs() < 1e-9);
    assert_eq!(WeekAxis::x_at(ms, "not a time"), None);
}
