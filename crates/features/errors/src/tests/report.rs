use std::path::Path;

use super::*;

const NOON: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn seen(conn: &mut Connection, at: i64) -> Record {
    let report = Report::new("usage", "warning", "A read failed");
    report.keep(conn, at, 0, true, None).unwrap().0
}

fn recover(conn: &Connection, at: i64) {
    conn.execute("UPDATE errors SET recovered_at = ?1", [at])
        .unwrap();
}

#[test]
fn an_error_that_recovered_began_again_when_it_came_back() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    seen(&mut conn, NOON);
    recover(&conn, NOON + 60);
    assert_eq!(seen(&mut conn, NOON + DAY).began(), NOON + DAY);
    assert_eq!(
        seen(&mut conn, NOON + 3 * DAY).began(),
        NOON + DAY,
        "a quiet spell is no recovery"
    );
}

#[test]
fn an_error_with_no_recovery_began_when_it_was_first_seen() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    seen(&mut conn, NOON);
    assert_eq!(seen(&mut conn, NOON + DAY).began(), NOON);
}
