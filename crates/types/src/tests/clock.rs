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
fn the_seconds_spent_are_rounded_and_a_pinned_clock_spends_none() {
    let began = |ago| {
        Instant::now()
            .checked_sub(Duration::from_millis(ago))
            .unwrap()
    };
    assert_eq!(seconds_since(began(1100)), 1);
    assert_eq!(seconds_since(began(1600)), 2);
    std::env::set_var("PRW_NOW", "2026-11-13T12:29:00Z");
    assert_eq!(seconds_since(began(1600)), 0);
    std::env::remove_var("PRW_NOW");
}

#[test]
fn stamps_and_days_round_trip() {
    let secs = parse("2028-02-29T23:59:58Z").unwrap();
    assert_eq!(stamp(secs), "2028-02-29T23:59:58Z");
    assert_eq!(file_stamp(secs), "20280229T235958Z");
    assert_eq!(parse_file_stamp("20280229T235958Z"), Some(secs));
    assert_eq!(parse_file_stamp("20280229T235958Z-2"), None);
    assert_eq!(day(secs + 2), "2028-03-01");
    assert_eq!(parse("2026-13-01"), None);
}

fn at(stamp: &str) -> i64 {
    parse(stamp).unwrap()
}

#[test]
fn a_time_is_said_by_how_far_it_is() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = at("2026-11-02T10:00:00Z");
    assert_eq!(when(at("2026-11-02T09:22:00Z"), now), "09:22");
    assert_eq!(when(at("2026-11-01T23:50:00Z"), now), "yesterday 23:50");
    assert_eq!(when(at("2026-11-03T08:00:00Z"), now), "tomorrow 08:00");
    assert_eq!(when(at("2026-10-31T14:41:00Z"), now), "Sat 14:41");
    assert_eq!(when(at("2026-09-26T14:41:00Z"), now), "26 Sept 14:41");
    assert_eq!(when(at("2025-12-24T07:05:00Z"), now), "24 Dec 2025 07:05");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn a_span_is_rounded_as_the_pages_do() {
    assert_eq!(span(42), "42 s");
    assert_eq!(span(38 * 60), "38 min");
    assert_eq!(span(59 * 60 + 40), "1 h");
    assert_eq!(span(3 * 3600), "3 h");
    assert_eq!(span(23 * 3600 + 40 * 60), "1 d");
    assert_eq!(span(2 * 86400), "2 d");
    assert_eq!(span(6 * 86400 + 80_000), "1 w");
    assert_eq!(span(18 * 604_800), "18 w");
    assert_eq!(span(-5), "0 s");
}

#[test]
fn a_long_time_names_its_weekday_day_and_month() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    assert_eq!(long(at("2026-11-19T14:02:00Z")), "Thu 19 Nov 14:02");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn day_name_says_today_yesterday_then_the_day() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = at("2026-11-23T10:00:00Z");
    assert_eq!(day_name(at("2026-11-23T00:05:00Z"), now), "Today");
    assert_eq!(day_name(at("2026-11-22T23:50:00Z"), now), "Yesterday");
    assert_eq!(day_name(at("2026-11-20T14:41:00Z"), now), "Friday 20 Nov");
    assert_eq!(day_name(at("2026-09-25T14:41:00Z"), now), "Friday 25 Sept");
    assert_eq!(
        day_name(at("2025-12-24T07:05:00Z"), now),
        "Wednesday 24 Dec 2025"
    );
    assert_eq!(day_name(at("2026-11-24T08:00:00Z"), now), "Tuesday 24 Nov");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
    assert_eq!(day_name(at("2026-11-22T23:50:00Z"), now), "Today");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn a_working_line_counts_its_time_to_the_second_then_the_minute() {
    assert_eq!(held(40), "40 s");
    assert_eq!(held(179), "2 min 59 s");
    assert_eq!(held(3900), "1 h 05 min");
    assert_eq!(held(-3), "0 s");
}

#[test]
fn last_workday_skips_weekends_across_every_weekday() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let cases = [
        ("2026-12-14T09:00:00Z", "Friday 11 Dec"),
        ("2026-12-15T09:00:00Z", "Monday 14 Dec"),
        ("2026-12-16T09:00:00Z", "Tuesday 15 Dec"),
        ("2026-12-17T09:00:00Z", "Wednesday 16 Dec"),
        ("2026-12-18T09:00:00Z", "Thursday 17 Dec"),
        ("2026-12-19T09:00:00Z", "Friday 18 Dec"),
        ("2026-12-20T09:00:00Z", "Friday 18 Dec"),
    ];
    for (now, expected) in cases {
        assert_eq!(last_workday(at(now)), expected, "{now}");
    }
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn a_stamp_of_24_bytes_with_a_letter_of_two_bytes_across_the_19th_is_refused() {
    assert_eq!(parse_ms("2026-12-17T10:20:3\u{e9}.12Z"), None);
}

#[test]
fn week_monday_returns_local_monday_for_every_weekday_and_offset() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    assert_eq!(week_monday(at("2026-12-14T00:00:00Z")), "2026-12-14");
    assert_eq!(week_monday(at("2026-12-18T15:00:00Z")), "2026-12-14");
    assert_eq!(week_monday(at("2026-12-20T23:59:59Z")), "2026-12-14");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
    assert_eq!(week_monday(at("2026-12-20T22:30:00Z")), "2026-12-21");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn the_wait_ends_when_the_span_text_changes() {
    let ages = [
        0,
        1,
        42,
        59,
        60,
        89,
        90,
        310,
        3569,
        3570,
        3 * 3600,
        23 * 3600 + 29 * 60 + 59,
        23 * 3600 + 30 * 60,
        2 * 86400 + 5000,
        6 * 86400 + 43_000,
        6 * 86400 + 43_200,
        3 * 604_800 + 11,
        40 * 604_800,
    ];
    for age in ages {
        let wait = i64::try_from(span_change(age).as_secs()).unwrap();
        assert!(wait >= 1, "age {age}");
        assert_eq!(span(age + wait - 1), span(age), "age {age} wait {wait}");
        assert_ne!(span(age + wait), span(age), "age {age} wait {wait}");
    }
}

#[test]
fn the_wait_of_a_young_span_is_one_second() {
    assert_eq!(span_change(30), Duration::from_secs(1));
    assert_eq!(span_change(-5), Duration::from_secs(1));
}

#[test]
fn calendar_boundaries_and_strict_lengths_hold() {
    let leap = parse("2028-02-29T00:00:00Z").unwrap();
    assert_eq!(stamp(leap), "2028-02-29T00:00:00Z");
    assert_eq!(day(leap), "2028-02-29");
    let non_leap = parse("2100-02-28T00:00:00Z").unwrap();
    assert_eq!(day(non_leap + DAY), "2100-03-01");

    let year_end = parse("2026-12-31T23:59:59Z").unwrap();
    assert_eq!(stamp(year_end + 1), "2027-01-01T00:00:00Z");

    assert_eq!(stamp(-1), "1969-12-31T23:59:59Z");
    assert_eq!(parse("1969-12-31T23:59:59Z"), Some(-1));
    assert_eq!(stamp_ms(-1), "1969-12-31T23:59:59.999Z");

    assert_eq!(parse("2026-1-01"), None);
    assert_eq!(parse("2026-01-01T00:00:00"), None);
    assert_eq!(parse("2026-01-01 00:00:00Z"), None);
}

#[test]
fn calendar_labels_cross_month_and_year_boundaries() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let jan_1 = at("2027-01-01T09:30:00Z");
    assert_eq!(week_monday(jan_1), "2026-12-28");
    assert_eq!(short_date("2026-12-31", jan_1), Some("31 Dec 2026".into()));
    assert_eq!(short_date("2027-09-05", jan_1), Some("5 Sep".into()));
    assert_eq!(
        dated(
            at("2026-12-31T00:00:00Z").div_euclid(DAY),
            jan_1.div_euclid(DAY)
        ),
        "31 Dec 2026"
    );
    assert_eq!(last_workday(jan_1), "Thursday 31 Dec");
    assert_eq!(month_day_time(at("2026-09-30T23:45:00Z")), "Sept 30 23:45");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn calendar_invalid_dates_and_times_are_rejected() {
    assert_eq!(parse("2026-02-30"), None);
    assert_eq!(parse("2026-02-30T00:00:00Z"), None);
    assert_eq!(parse("2026-01-01T24:00:00Z"), None);
    assert_eq!(parse("2026-01-01T12:60:00Z"), None);
}

#[test]
fn a_minute_span_says_minutes_under_an_hour_and_the_span_from_there() {
    for (secs, words) in [
        (-300, "0 min"),
        (0, "0 min"),
        (29, "0 min"),
        (45, "1 min"),
        (29 * 60, "29 min"),
        (60 * 60, "1 h"),
        (3 * DAY, "3 d"),
        (9 * DAY, "1 w"),
    ] {
        assert_eq!(minute_span(secs), words, "{secs} seconds");
    }
}

#[test]
fn a_shown_time_says_utc_first_and_the_zone_after() {
    const FOUR: i64 = 1_791_000_000;
    assert_eq!(zoned(FOUR, 3 * 3600), "04:00 UTC (07:00 GMT+3)");
    assert_eq!(
        zoned(FOUR, -(5 * 3600 + 1800)),
        "04:00 UTC (22:30 GMT-5:30)",
        "a half hour zone, across midnight"
    );
    assert_eq!(
        zoned(FOUR, 0),
        "04:00 UTC",
        "UTC alone when the zone is UTC"
    );
}

#[test]
fn parse_naive_reads_the_first_19_chars_and_rejects_bad_stamps() {
    let expected = at("2026-12-09T08:00:00Z");
    assert_eq!(parse_naive("2026-12-09T08:00:00"), Some(expected));
    assert_eq!(parse_naive("2026-12-09T08:00:00.123456"), Some(expected));
    assert_eq!(parse_naive("2026-12-09T08:00:00+02:00"), Some(expected));
    assert_eq!(parse_naive("2026-12-09T08:00:00Z"), Some(expected));

    assert_eq!(
        parse_naive("2028-02-29T23:59:59"),
        Some(at("2028-02-29T23:59:59Z"))
    );
    assert_eq!(parse_naive("2026-02-29T00:00:00"), None);

    assert_eq!(parse_naive(""), None);
    assert_eq!(parse_naive("2026-12-09"), None);
    assert_eq!(parse_naive("2026-12-09 08:00:00"), None);
    assert_eq!(parse_naive("2026-13-01T00:00:00"), None);
    assert_eq!(parse_naive("2026-12-09T25:00:00"), None);
    assert_eq!(parse_naive("2026-12-17T10:20:3\u{e9}"), None);
}
