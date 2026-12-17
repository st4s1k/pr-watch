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

#[test]
fn a_read_that_works_ends_the_failing_note_once() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = Faillog::of("docs");
    assert!(log.worked(&mut conn).is_none());
    log.failed(&mut conn, "HTTP 502", false, NOON);
    assert!(log.worked(&mut conn).unwrap().contains("recovered"));
    assert!(log.worked(&mut conn).is_none());
}
