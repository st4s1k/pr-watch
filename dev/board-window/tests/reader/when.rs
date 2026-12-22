use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::reader::when::When;

#[test]
fn a_time_of_today_has_no_date_and_one_of_another_day_has_its_date() {
    let zone = TimeZone::get("Europe/Athens").unwrap();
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

#[test]
fn the_day_of_a_said_time_is_all_its_words_but_the_clock() {
    let zone = TimeZone::get("Europe/Athens").unwrap();
    let now = "2026-12-13T09:00:00+02:00"
        .parse::<Timestamp>()
        .unwrap()
        .to_zoned(zone);
    let day = |at: &str| When::day(&When::said(at.parse().unwrap(), &now)).to_string();
    assert_eq!(day("2026-12-05T14:41:00+02:00"), "5 Dec");
    assert_eq!(day("2026-12-12T14:41:00+02:00"), "yesterday");
    assert_eq!(day("2026-12-10T14:41:00+02:00"), "Thu");
    assert_eq!(day("2026-12-13T08:41:00+02:00"), "08:41");
    assert_eq!(When::day("12-05 14:41"), "12-05");
    assert_eq!(When::day("not read"), "not read");
}
