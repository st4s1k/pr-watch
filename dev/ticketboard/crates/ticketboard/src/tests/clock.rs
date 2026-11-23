use super::*;

#[test]
fn stamps_and_days_round_trip() {
    let secs = parse("2028-02-29T23:59:58Z").expect("a time");
    assert_eq!(stamp(secs), "2028-02-29T23:59:58Z");
    assert_eq!(
        Civil::of_days(secs.div_euclid(DAY)),
        Civil {
            year: 2028,
            month: 2,
            day: 29
        }
    );
    assert_eq!(parse("2026-13-01"), None);
}

#[test]
fn a_jira_time_is_read_with_its_zone_and_without_its_fraction() {
    let noon = parse("2026-10-28T10:00:00Z").expect("a time");
    assert_eq!(jira_time("2026-10-28T12:00:00.000+0200"), Some(noon));
    assert_eq!(jira_time("2026-10-28T09:00:00.123-0100"), Some(noon));
    assert_eq!(jira_time("2026-10-28T10:00:00+0000"), Some(noon));
    assert_eq!(jira_time("not a time"), None);
}
