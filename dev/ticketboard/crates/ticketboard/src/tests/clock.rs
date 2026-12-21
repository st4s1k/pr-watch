use super::*;

#[test]
fn stamps_and_days_round_trip() {
    let secs = parse("2028-02-29T23:59:58Z").expect("a time");
    assert_eq!(stamp(secs), "2028-02-29T23:59:58Z");
    assert_eq!(parse("2026-13-01"), None);
}

#[test]
fn a_date_or_a_utc_time_reads_as_seconds_since_1970_and_stamps_back() {
    assert_eq!(parse("1970-01-01"), Some(0));
    assert_eq!(parse("2000-03-01"), Some(951868800));
    assert_eq!(parse("2028-02-29T23:59:58Z"), Some(1835481598));
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
    assert_eq!(stamp(951868800), "2000-03-01T00:00:00Z");
    assert_eq!(stamp(1835481598), "2028-02-29T23:59:58Z");
}

#[test]
fn anything_but_a_real_date_or_a_utc_time_of_that_one_shape_is_no_time() {
    for text in [
        "2026-13-01",
        "2026-00-10",
        "2026-10-32",
        "2026-10-06 09:20:00Z",
        "2026-10-6",
        "",
        "2026-10-06T09:20:00+0000",
        "2026-02-31",
        " 2026-1-01",
        "2026- 1-01",
        "2026-01-1T01:00:00Z",
        "2026-10-06T24:00:00Z",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn a_jira_time_is_read_with_its_zone_and_without_its_fraction() {
    let noon = parse("2026-10-28T10:00:00Z").expect("a time");
    assert_eq!(jira_time("2026-10-28T12:00:00.000+0200"), Some(noon));
    assert_eq!(jira_time("2026-10-28T09:00:00.123-0100"), Some(noon));
    assert_eq!(jira_time("2026-10-28T10:00:00+0000"), Some(noon));
    assert_eq!(jira_time("not a time"), None);
}
