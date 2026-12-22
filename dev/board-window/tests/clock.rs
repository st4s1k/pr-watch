use jiff::tz::TimeZone;
use prw_dev::clock::*;

#[test]
fn the_kept_share_counts_the_weekend() {
    let tz = TimeZone::get("Europe/Berlin").unwrap();
    let t = |s: &str| Clock::iso(s, &tz).unwrap();
    let reset = t("2026-11-16T07:00:00");
    assert_eq!(
        Clock::kept_left(
            t("2026-11-10T13:01:00"),
            reset,
            18.0,
            10.0,
            Some(5.0),
            100.0,
            &tz
        ),
        Some(50.0)
    );
    assert_eq!(
        Clock::kept_left(
            t("2026-11-14T10:00:00"),
            reset,
            18.0,
            10.0,
            Some(5.0),
            100.0,
            &tz
        ),
        Some(10.0)
    );
    assert_eq!(
        Clock::kept_left(
            t("2026-11-10T13:01:00"),
            reset,
            18.0,
            10.0,
            None,
            100.0,
            &tz
        ),
        Some(40.0),
        "no weekend share: none kept"
    );
}

#[test]
fn the_kept_share_leaves_the_builds_their_floor() {
    let tz = TimeZone::get("Europe/Berlin").unwrap();
    let t = |s: &str| Clock::iso(s, &tz).unwrap();
    let reset = t("2026-11-16T07:00:00");
    assert_eq!(
        Clock::kept_left(t("2026-11-10T13:01:00"), reset, 18.0, 30.0, None, 75.0, &tz),
        Some(75.0)
    );
    assert_eq!(
        Clock::kept_left(
            t("2026-11-10T13:01:00"),
            reset,
            18.0,
            30.0,
            None,
            100.0,
            &tz
        ),
        Some(100.0),
        "floor 0: as before"
    );
}
