// When a timed job runs (src/reader/jobclock.rs): a cron line, due once a time of it passed since the job last started (the
// anacron rule: a time missed while the Mac sleeps runs at the next look), an empty line is Off, a line croner refuses is an error.
// The 02:00 cases are cron cases, for any job; the tests job has no line.
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use prw_dev::reader::jobclock::{JobClock, TIMED};

fn at(day: i8, h: i8, m: i8) -> Zoned {
    date(2026, 11, day).at(h, m, 0, 0).to_zoned(TimeZone::UTC).unwrap()
}

fn ts(z: &Zoned) -> Option<Timestamp> {
    Some(z.timestamp())
}

#[test]
fn a_missed_time_runs_at_the_next_look() {
    let last = ts(&at(7, 11, 0));
    assert!(JobClock::due("15 12 * * *", last, &at(7, 14, 0)), "12:15 passed while nothing looked");
    assert!(!JobClock::due("15 12 * * *", last, &at(7, 12, 14)), "12:15 has not come");
    assert!(JobClock::due("15 12 * * *", last, &at(7, 12, 15)), "at the time itself");
    assert!(!JobClock::due("15 12 * * *", ts(&at(7, 12, 20)), &at(7, 23, 0)), "it started after the time: tomorrow");
}

#[test]
fn never_started_is_due() {
    assert!(JobClock::due("15 12 * * *", None, &at(7, 3, 0)));
    assert_eq!(JobClock::next_words("15 12 * * *", None, &at(7, 3, 0)), "at the next look");
}

#[test]
fn an_empty_line_is_off() {
    assert!(!JobClock::due("", None, &at(7, 14, 0)));
    assert!(!JobClock::due("  ", ts(&at(1, 0, 0)), &at(7, 14, 0)));
    assert_eq!(JobClock::next_words("", None, &at(7, 14, 0)), "Off");
    assert!(matches!(JobClock::parse(""), Ok(None)));
}

#[test]
fn a_wrong_line_is_refused() {
    assert!(JobClock::parse("61 * * * *").is_err());
    assert!(JobClock::parse("often").is_err());
    assert!(matches!(JobClock::parse("15 12 * * *"), Ok(Some(_))));
    assert!(!JobClock::due("61 * * * *", None, &at(7, 14, 0)), "a line that does not read starts nothing");
}

#[test]
fn the_next_run_says_its_time_and_the_line_in_words() {
    let words = JobClock::next_words("15 12 * * *", ts(&at(7, 12, 20)), &at(7, 13, 0));
    assert!(words.starts_with("Sun 8 Nov 12:15 · "), "{words}");
    assert!(words.len() > "Sun 8 Nov 12:15 · ".len(), "croner's words follow: {words}");
}

#[test]
fn the_line_is_the_stored_one_else_the_default_and_a_stored_wrong_one_reads_as_off() {
    let stored = r#"{"systems": {"model": "opus", "when": "0 6 * * *"}, "finder": {"when": "99 * * * *"}}"#;
    assert_eq!(JobClock::line_in(stored, "systems"), "0 6 * * *");
    assert_eq!(JobClock::line_in(r#"{"systems": {"when": "99 * * * *"}}"#, "systems"), "", "a line that does not read is Off");
    assert_eq!(JobClock::line_in(stored, "docsweep"), "", "the docs sweep has no line: the release runs it");
    assert_eq!(JobClock::line_in(stored, "tests"), "", "the tests job has no line: the release cut runs its suite");
    assert_eq!(JobClock::line_in(stored, "release"), "", "the release cut has no line");
    assert_eq!(JobClock::line_in("not json", "systems"), "40 18 * * *");
    assert_eq!(TIMED.map(|(k, _)| k), ["systems"]);
    assert_eq!(JobClock::stamp(0), None);
}

// a line "0 2 * * *", as the tests job had it
#[test]
fn the_night_run_is_due_after_two() {
    let night = "0 2 * * *";
    assert!(JobClock::due(night, None, &at(7, 14, 41))); // none ever
    assert!(JobClock::due(night, ts(&at(7, 1, 30)), &at(7, 14, 41)));
    assert!(!JobClock::due(night, ts(&at(7, 2, 30)), &at(7, 14, 41)));
    assert!(!JobClock::due(night, ts(&at(6, 2, 30)), &at(7, 1, 0)));
    assert!(JobClock::due(night, ts(&at(6, 2, 30)), &at(7, 2, 0)), "at 02:00 itself");
}

#[test]
fn a_when_that_is_no_line_reads_as_off() {
    assert_eq!(JobClock::line_in(r#"{"systems": {"when": 5}}"#, "systems"), "");
    assert_eq!(JobClock::line_in(r#"{"systems": {"when": null}}"#, "systems"), "40 18 * * *", "null is not set");
}

#[test]
fn a_time_in_a_clock_change_runs_once() {
    let berlin = TimeZone::get("Europe/Berlin").unwrap();
    let at = |m: i8, d: i8, h: i8, min: i8| date(2026, m, d).at(h, min, 0, 0).to_zoned(berlin.clone()).unwrap();
    // 29 March 2026: 02:30 does not exist; 25 October: 02:30 happens twice
    assert!(JobClock::due("30 2 * * *", ts(&at(3, 28, 3, 0)), &at(3, 29, 4, 0)), "the missed 02:30 runs after the gap");
    assert!(!JobClock::due("30 2 * * *", ts(&at(3, 29, 4, 0)), &at(3, 29, 23, 0)), "and not again that day");
    let first = date(2026, 10, 25).at(2, 40, 0, 0).to_zoned(berlin.clone()).unwrap();
    assert!(!JobClock::due("30 2 * * *", ts(&first), &at(10, 25, 12, 0)), "started after the first 02:30: the repeated hour does not run it twice");
}
