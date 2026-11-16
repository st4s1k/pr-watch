use super::*;

#[test]
fn the_kept_share_counts_the_weekend() {
    let tz = TimeZone::get("Europe/Berlin").unwrap();
    let t = |s: &str| Clock::iso(s, &tz).unwrap();
    let reset = t("2026-11-16T07:00:00");
    // Tue 13:01: Tue to Fri = 4 × 10, Sat and Sun = 2 × 5
    assert_eq!(Clock::kept_left(t("2026-11-10T13:01:00"), reset, 18.0, 10.0, Some(5.0), &tz), Some(50.0));
    // Sat 10:00: no work day, 2 weekend days
    assert_eq!(Clock::kept_left(t("2026-11-14T10:00:00"), reset, 18.0, 10.0, Some(5.0), &tz), Some(10.0));
    assert_eq!(Clock::kept_left(t("2026-11-10T13:01:00"), reset, 18.0, 10.0, None, &tz), Some(40.0), "no weekend share: none kept");
}
