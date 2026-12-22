use prw_dev::cmds::usage::lines::Line;

#[test]
fn the_weeks_line_reaches_100_at_the_reset() {
    let (now, reset) = (1_000_000, 1_000_000 + 48 * 86_400_000 / 10);
    let l = Line::week(50.0, now, reset);
    assert!((l.per_day() - 50.0 / 4.8).abs() < 1e-9, "{}", l.per_day());
    assert_eq!((l.at(now), l.at(reset)), (50.0, 100.0));
    assert_eq!(Line::week(120.0, now, reset).per_sec, 0.0);
    assert_eq!(Line::week(50.0, reset, reset).per_sec, 0.0);
}
