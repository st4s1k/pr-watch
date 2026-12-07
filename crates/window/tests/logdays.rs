use prw_types::clock;
use prw_window::logdays::LogDays;
use prw_window::logs::{LogFilter, LogLine, LogName};

const NOW: i64 = 1_795_000_000;

fn line(n: i64, at: &str, repo: &str) -> LogLine {
    LogLine {
        n,
        at: at.into(),
        repo: Some(repo.into()),
        ..LogLine::default()
    }
}

fn lines() -> Vec<LogLine> {
    vec![
        line(1, "2026-11-22T09:00:00Z", "api"),
        line(2, "2026-11-23T08:00:00Z", "web"),
        line(3, "2026-11-23T10:00:00Z", "api"),
    ]
}

fn kept() -> (Vec<LogLine>, LogDays) {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let lines = lines();
    let days = LogDays::of(LogName::Events, 4, &lines, &LogFilter::default(), NOW);
    (lines, days)
}

#[test]
fn a_list_fits_what_it_was_built_from() {
    let (_, days) = kept();
    assert!(days.fits(LogName::Events, 4, &LogFilter::default(), NOW));
}

#[test]
fn a_list_fits_a_later_moment_of_the_same_day() {
    let (_, days) = kept();
    assert!(days.fits(LogName::Events, 4, &LogFilter::default(), NOW + 1));
}

#[test]
fn a_list_not_built_yet_fits_nothing() {
    assert!(!LogDays::default().fits(LogName::Events, 0, &LogFilter::default(), NOW));
}

#[test]
fn a_list_no_longer_fits_when_the_log_has_a_new_answer() {
    let (_, days) = kept();
    assert!(!days.fits(LogName::Events, 5, &LogFilter::default(), NOW));
}

#[test]
fn a_list_no_longer_fits_when_the_filter_changes() {
    let (_, days) = kept();
    let filter = LogFilter {
        repo: Some("api".into()),
        ..LogFilter::default()
    };
    assert!(!days.fits(LogName::Events, 4, &filter, NOW));
}

#[test]
fn a_list_no_longer_fits_when_another_log_is_picked() {
    let (_, days) = kept();
    assert!(!days.fits(LogName::Errors, 4, &LogFilter::default(), NOW));
}

#[test]
fn a_list_no_longer_fits_the_next_day() {
    let (_, days) = kept();
    assert!(!days.fits(LogName::Events, 4, &LogFilter::default(), NOW + clock::DAY));
}

#[test]
fn the_days_hold_the_lines_the_filter_shows_newest_first() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let lines = lines();
    let filter = LogFilter {
        repo: Some("api".into()),
        ..LogFilter::default()
    };
    let days = LogDays::of(LogName::Events, 4, &lines, &filter, NOW);
    let shown: Vec<Vec<i64>> = days
        .days()
        .iter()
        .map(|day| day.lines(&lines).map(|line| line.n).collect())
        .collect();
    assert_eq!(shown, [vec![3], vec![1]]);
}
