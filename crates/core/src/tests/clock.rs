use super::*;

#[test]
fn local_minutes_follow_the_zone() {
    let noon = parse("2026-11-02T12:30:00Z").unwrap();
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "-90");
    assert_eq!(local_minutes(noon), 11 * 60);
    assert_eq!(local_time(noon), "11:00");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "720");
    assert_eq!(local_minutes(noon), 30);
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn stamps_and_days_round_trip() {
    let secs = parse("2028-02-29T23:59:58Z").unwrap();
    assert_eq!(stamp(secs), "2028-02-29T23:59:58Z");
    assert_eq!(day(secs + 2), "2028-03-01");
    assert_eq!(parse("2026-13-01"), None);
}
