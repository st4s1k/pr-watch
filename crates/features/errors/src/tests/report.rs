use std::path::Path;
use std::sync::{Arc, Mutex};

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

#[test]
fn a_report_sends_its_notice_through_the_set_notifier() {
    let dir = std::env::temp_dir().join(format!("prw-report-notifier-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let notices = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&notices);
    let mut notifier = prw_core::notifier::MockNotifier::new();
    notifier.expect_send().returning(move |title, notice| {
        kept.lock()
            .unwrap()
            .push((title.to_string(), notice.clone()));
    });
    Report::notices_through(Arc::new(notifier));
    let (record, _) = Report::new("usage", "critical", "A read failed")
        .send(&state_dir)
        .unwrap();
    let told = notices.lock().unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "PR Watch");
    assert_eq!(told[0].1.message, record.notice_words().0);
    let _ = std::fs::remove_dir_all(&dir);
}
