use std::path::Path;

use prw_store::store;

use super::*;

const NOON: i64 = 1_800_000_000;

#[test]
fn a_failure_is_said_still_failing_only_after_the_half_hour() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    assert!(matches!(
        log.failed(&mut conn, "HTTP 502", false, NOON),
        Some((_, false))
    ));
    assert!(log
        .failed(&mut conn, "HTTP 502", false, NOON + 300)
        .is_none());
    let (line, still) = log
        .failed(&mut conn, "HTTP 502", false, NOON + REMIND)
        .unwrap();
    assert!(still);
    assert!(line.contains("docs still failing since"));
}

fn kept(conn: &store::Db) -> keep::ReadFailing {
    keep::Keep::on(conn).read_failing("docs").unwrap().unwrap()
}

#[test]
fn an_outage_whose_text_changes_keeps_its_start_and_is_still_failing_after_the_half_hour() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    for (minutes, why) in [(0, "HTTP 502"), (10, "HTTP 503"), (20, "HTTP 502")] {
        let said = log.failed(&mut conn, why, false, NOON + minutes * 60);
        assert_eq!(said, Some((why.to_string(), false)), "+{minutes} min");
        assert_eq!(kept(&conn).since, NOON, "+{minutes} min");
    }

    let (line, still) = log
        .failed(&mut conn, "HTTP 503", false, NOON + 30 * 60)
        .unwrap();

    assert!(still, "{line}");
    let start = Faillog::hour_minute(NOON);
    assert_eq!(
        line,
        format!("docs still failing since {start} UTC: HTTP 503")
    );
    assert_eq!(kept(&conn).since, NOON);
}

#[test]
fn a_text_that_changes_at_each_check_is_still_failing_once_each_half_hour() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    let still_at: Vec<i64> = (0..=60)
        .filter(|minute| {
            let why = format!("no answer to request {minute}");
            log.failed(&mut conn, &why, false, NOON + minute * 60)
                .is_some_and(|(_, still)| still)
        })
        .collect();
    assert_eq!(still_at, [30, 60]);
}

#[test]
fn the_failing_note_holds_the_text_and_the_network_flag_of_the_last_failure() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    log.failed(&mut conn, "HTTP 502", false, NOON);
    log.failed(&mut conn, "connection reset", false, NOON + 60);
    assert!(log
        .failed(&mut conn, "connection reset", true, NOON + 120)
        .is_none());

    let last = kept(&conn);
    assert_eq!(last.why, "connection reset");
    assert!(last.network);
}

#[test]
fn a_read_that_works_ends_the_failing_note_once() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    assert!(log.worked(&mut conn, NOON).is_none());
    log.failed(&mut conn, "HTTP 502", false, NOON);
    assert!(log
        .worked(&mut conn, NOON + 60)
        .unwrap()
        .contains("recovered"));
    assert!(log.worked(&mut conn, NOON + 120).is_none());
}

#[test]
fn slow_miss_is_silent_on_first_logs_on_second_and_resets_on_worked() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    assert!(log.slow(&mut conn, "took over 8 s", NOON).is_none());
    assert!(keep::Keep::on(&conn)
        .note_get(KIND, "docs")
        .unwrap()
        .is_none());
    assert!(log.worked(&mut conn, NOON + 30).is_none());

    assert!(log.slow(&mut conn, "took over 8 s", NOON + 60).is_none());
    let (line, still) = log.slow(&mut conn, "took over 8 s", NOON + 120).unwrap();
    assert!(!still);
    assert_eq!(line, "took over 8 s");
    assert!(keep::Keep::on(&conn)
        .note_get(KIND, "docs")
        .unwrap()
        .is_some());

    assert!(log
        .worked(&mut conn, NOON + 150)
        .unwrap()
        .contains("recovered"));
    assert!(log.slow(&mut conn, "took over 8 s", NOON + 180).is_none());
}

#[test]
fn worked_stamps_read_well_even_with_no_prior_failure_and_errors_keep_it() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    assert!(log.worked(&mut conn, NOON).is_none());
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(keep::READ_WELL, "docs")
            .unwrap()
            .as_deref(),
        Some(NOON.to_string().as_str())
    );

    log.slow(&mut conn, "took over 8 s", NOON + 60);
    log.failed(&mut conn, "HTTP 502", false, NOON + 120);
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(keep::READ_WELL, "docs")
            .unwrap()
            .as_deref(),
        Some(NOON.to_string().as_str())
    );

    log.worked(&mut conn, NOON + 240);
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(keep::READ_WELL, "docs")
            .unwrap()
            .as_deref(),
        Some((NOON + 240).to_string().as_str())
    );
}

#[test]
fn failed_and_slow_redact_secrets_before_storing_and_returning() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    let gh_tok = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    let why = format!("HTTP 401 with {gh_tok} and Authorization: Bearer tokValue1234567890");

    let (line, still) = log.failed(&mut conn, &why, false, NOON).unwrap();
    assert!(!still);
    assert!(!line.contains(gh_tok), "{line}");
    assert!(!line.contains("tokValue1234567890"), "{line}");
    assert!(line.contains("<secret>"), "{line}");

    let stored = kept(&conn);
    assert!(!stored.why.contains(gh_tok), "{}", stored.why);
    assert!(!stored.why.contains("tokValue1234567890"), "{}", stored.why);
    assert!(stored.why.contains("<secret>"), "{}", stored.why);

    let slow_log = Faillog::of("api");
    let slow_why = format!("slow with https://me:hunter2@host.test?token=tok987");
    assert!(slow_log.slow(&mut conn, &slow_why, NOON).is_none());
    let (slow_line, _) = slow_log.slow(&mut conn, &slow_why, NOON + 60).unwrap();
    assert!(!slow_line.contains("hunter2"), "{slow_line}");
    assert!(!slow_line.contains("tok987"), "{slow_line}");
    assert!(slow_line.contains("<secret>"), "{slow_line}");
    let slow_stored = keep::Keep::on(&conn).read_failing("api").unwrap().unwrap();
    assert!(!slow_stored.why.contains("hunter2"), "{}", slow_stored.why);
    assert!(!slow_stored.why.contains("tok987"), "{}", slow_stored.why);
}
