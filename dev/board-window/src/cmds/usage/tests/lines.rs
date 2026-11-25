use super::*;

#[test]
fn the_rate_is_one_line_for_the_week() {
    let (start, reset) = (1_000_000, 1_000_000 + 7 * 86_400_000);
    let l = Line::rate(5.0, 2.0, start);
    let at = |days: i64| l.at(start + days * 86_400_000);
    assert_eq!((at(0), at(1), at(2)), (2.0, 7.0, 12.0));
    assert_eq!(Line::rate(60.0, 2.0, start).at(reset), 100.0); // capped
                                                               // room unused on day 1 is still there on day 2: a use of 3 % by day 1 leaves 4 % at day 1, and 9 % at day 2
    let own = |days: i64, used: f64| at(days) - used;
    assert_eq!((own(1, 3.0), own(2, 3.0)), (4.0, 9.0));
    let t = Track::Line(l);
    assert!(
        !t.gate(3.0, 3.0, start + 2 * 86_400_000, reset, 0.0, 100.0)
            .over
    ); // under the line at day 2
}

#[test]
fn the_weeks_line_reaches_100_at_the_reset() {
    let (now, reset) = (1_000_000, 1_000_000 + 48 * 86_400_000 / 10);
    let l = Line::week(50.0, now, reset);
    assert!((l.per_day() - 50.0 / 4.8).abs() < 1e-9, "{}", l.per_day());
    assert_eq!((l.at(now), l.at(reset)), (50.0, 100.0));
    assert_eq!(Line::week(120.0, now, reset).per_sec, 0.0); // a week over 100 climbs no more
    assert_eq!(Line::week(50.0, reset, reset).per_sec, 0.0); // nor one past its reset
}
