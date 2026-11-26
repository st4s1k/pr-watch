use super::*;

#[test]
fn a_time_of_today_has_no_date_and_one_of_another_day_has_its_date() {
    let zone = TimeZone::get("Europe/Chisinau").unwrap();
    let now: Timestamp = "2026-10-31T00:55:00+02:00".parse().unwrap();
    let until = |at: &str| at.parse::<Timestamp>().unwrap().as_second();
    let today = until("2026-10-31T18:41:00+02:00");
    assert_eq!(
        When::back(today, now, &zone, "at ").as_deref(),
        Some("at 18:41")
    );
    assert_eq!(When::back(today, now, &zone, "").as_deref(), Some("18:41"));
    let week = until("2026-11-06T18:41:42+02:00");
    assert_eq!(
        When::back(week, now, &zone, "at ").as_deref(),
        Some("Fri 6 Nov 18:41")
    );
    assert_eq!(
        When::back(week, now, &zone, "").as_deref(),
        Some("Fri 6 Nov 18:41")
    );
    let near = until("2026-11-01T00:10:00+02:00");
    assert_eq!(
        When::back(near, now, &zone, "at ").as_deref(),
        Some("Sun 1 Nov 00:10")
    );
    assert_eq!(
        When::back(until("2026-10-30T18:41:00+02:00"), now, &zone, "at "),
        None
    );
}
