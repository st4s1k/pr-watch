use std::path::Path;
use std::sync::Arc;

use super::*;
use prw_core::errorreport::ErrorSeverity;
use prw_core::notifier::KeptNotices;
use prw_types::fresh_dir;

const NOON: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn seen(conn: &mut Db, at: i64) -> Record {
    let report = Report::new("usage", "warning", "A read failed");
    report.keep(conn, at, 0, true, None).unwrap().0
}

fn recover(conn: &Db, at: i64) {
    conn.write(|tx| tx.exec("UPDATE errors SET recovered_at = ?1", [at]))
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

pub(crate) fn kept_notices() -> KeptNotices {
    let notices = KeptNotices::default();
    Report::notices_through(Arc::new(notices.clone()));
    notices
}

#[test]
fn a_report_sends_its_notice_through_the_set_notifier() {
    let dir = fresh_dir("prw-report-notifier");
    let state_dir = StateDir::new(&dir);
    let notices = kept_notices();
    let (record, _) = Report::new("usage", "critical", "A read failed")
        .send(&state_dir)
        .unwrap();
    let told = notices.all();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "PR Watch");
    assert_eq!(told[0].1.message, record.notice_words().0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_error_is_announced_once_and_again_when_it_comes_back() {
    let dir = fresh_dir("prw-report-comes-back");
    let state_dir = StateDir::new(&dir);
    let notices = kept_notices();
    let sent_at = |at: &str| {
        clock::fix(at);
        let report = Report::new("watcher", "error", "The check failed");
        report.send(&state_dir).unwrap().0
    };
    sent_at("2026-11-02T10:00:00Z");
    let record = sent_at("2026-11-02T10:01:00Z");
    assert_eq!(notices.all().len(), 1, "announced once");

    let mut conn = store::open(&state_dir.db()).unwrap();
    Record::acknowledge(&mut conn, Some(&[record.id]), clock::now()).unwrap();
    assert!(sent_at("2026-11-02T11:30:00Z").back);
    assert_eq!(notices.all().len(), 2, "announced as it is back");
    let _ = std::fs::remove_dir_all(&dir);
}

fn with_notifications_off(name: &str) -> StateDir {
    let state_dir = StateDir::new(fresh_dir(name));
    std::fs::write(state_dir.config(), r#"{"notifications": {"on": false}}"#).unwrap();
    state_dir
}

#[test]
fn an_open_error_that_becomes_critical_is_announced_at_once() {
    let state_dir = with_notifications_off("prw-report-rises");
    let notices = kept_notices();
    let send = |severity: &str| {
        Report::new("login", severity, "Signed in as someone else")
            .send(&state_dir)
            .unwrap()
            .0
    };
    send("error");
    assert_eq!(notices.all().len(), 0, "the switch is off");
    send("critical");
    assert_eq!(notices.all().len(), 1);
    send("critical");
    assert_eq!(notices.all().len(), 1, "told once");
    let _ = std::fs::remove_dir_all(&state_dir);
}

#[test]
fn an_acknowledged_error_that_becomes_critical_stays_silent() {
    let state_dir = with_notifications_off("prw-report-rises-acknowledged");
    let notices = kept_notices();
    let send = |severity: &str| {
        Report::new("login", severity, "Signed in as someone else")
            .send(&state_dir)
            .unwrap()
            .0
    };
    let record = send("error");
    let mut conn = store::open(&state_dir.db()).unwrap();
    Record::acknowledge(&mut conn, Some(&[record.id]), clock::now()).unwrap();
    assert!(send("critical").acknowledged());
    assert_eq!(notices.all().len(), 0);
    let _ = std::fs::remove_dir_all(&state_dir);
}

#[test]
fn one_refused_token_of_two_repos_is_one_notice_and_one_when_it_works_again() {
    let state_dir = with_notifications_off("prw-report-one-token");
    let notices = kept_notices();
    clock::fix("2026-11-02T22:00:00Z");
    for repo in ["orders", "web"] {
        let line = format!("{repo} still failing since 21:30 UTC: Bad credentials (HTTP 401)");
        let mut report = Report::new("watcher", "critical", &line);
        report.repo = Some(repo.into());
        report.send(&state_dir).unwrap();
    }
    assert_eq!(notices.all().len(), 1);

    Record::recovered(&state_dir, "watcher");
    clock::fix("2026-11-02T22:10:00Z");
    Record::announce_recovered(&state_dir);
    assert_eq!(notices.all().len(), 2);
    let _ = std::fs::remove_dir_all(&state_dir);
}

#[test]
fn an_over_budget_span_keeps_one_quiet_slow_row() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let over = |ms| Over {
        words: "A GitHub call",
        limit: "10 s",
        ms,
        own_ms: None,
        step: None,
        pane: None,
    };
    let keep = |conn: &mut Db, ms, at| {
        let report = Report::slow(&over(ms));
        report.keep(conn, at, 0, report.quiet, None).unwrap()
    };
    keep(&mut conn, 12_000.0, NOON);
    let (record, _, said) = keep(&mut conn, 15_000.0, NOON + 60);
    let rows: i64 = conn
        .rx()
        .query_row("SELECT COUNT(*) FROM errors", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1);
    assert_eq!(record.count, 2);
    assert!(!said, "a slow span gives no notification");
    assert_eq!(record.severity, "warning");
    assert_eq!(record.message, "A GitHub call took longer than 10 s");
    assert_eq!(record.detail.as_deref(), Some("It took 15000 ms."));
}

#[test]
fn the_history_keeps_what_happened_and_the_record_its_own_detail() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let mut report = Report::new("background sessions", "info", "Refused this week");
    report.detail = Some("Total: 2.".into());
    report.occurrence = Some("cd sub --token=abc".into());
    let (record, _, _) = report.keep(&mut conn, NOON, 0, true, None).unwrap();
    assert_eq!(record.detail.as_deref(), Some("Total: 2."));
    report.occurrence = None;
    report.keep(&mut conn, NOON, 0, true, None).unwrap();
    let kept: Vec<_> = crate::Occurrence::history(&conn, 0, 10)
        .unwrap()
        .into_iter()
        .map(|line| line.detail.unwrap())
        .collect();
    assert_eq!(kept, ["cd sub --token=<secret>", "Total: 2."]);
}

#[test]
fn a_slow_frame_names_its_slowest_step_in_the_detail() {
    let over = Over {
        words: "A window frame",
        limit: "0.1 s",
        ms: 312.4,
        own_ms: None,
        step: Some(("dev_panes".into(), 307.0)),
        pane: None,
    };
    assert_eq!(
        Report::slow(&over).detail.as_deref(),
        Some("It took 312 ms. Slowest step: dev_panes, 307 ms.")
    );
}

#[test]
fn error_severity_matches_rules_severities() {
    let words = [
        ErrorSeverity::Info,
        ErrorSeverity::Warning,
        ErrorSeverity::Error,
        ErrorSeverity::Critical,
    ]
    .map(ErrorSeverity::word);
    assert_eq!(words, crate::rules::SEVERITIES);
}

#[test]
fn same_failed_save_ten_times_keeps_one_row_count_ten() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    for step in 0..10 {
        let report = Report::save_failure("refused note", "readonly (branch.rs:107)");
        let (record, _, said) = report
            .keep(&mut conn, NOON + step, 0, report.quiet, None)
            .unwrap();
        assert!(!said);
        assert!(report.quiet);
        assert_eq!(record.count, step + 1);
    }
    let rows: i64 = conn
        .rx()
        .query_row("SELECT COUNT(*) FROM errors", [], |row| row.get(0))
        .unwrap();
    let count: i64 = conn
        .rx()
        .query_row(
            "SELECT count FROM errors WHERE source = 'save'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 1);
    assert_eq!(count, 10);
}

#[test]
fn explicit_key_keeps_two_weekly_guard_records_separate() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    for monday in ["2026-12-14", "2026-12-21"] {
        let mut report = Report::new(
            "background sessions",
            "info",
            &format!("Steps the guard refused, week of {monday}"),
        );
        report.quiet = true;
        report.key = Some(format!("background sessions|guard-week|{monday}"));
        let (_, _, said) = report.keep(&mut conn, NOON, 0, report.quiet, None).unwrap();
        assert!(!said);
    }
    let rows: i64 = conn
        .rx()
        .query_row("SELECT COUNT(*) FROM errors", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 2);
}

#[test]
fn a_slow_frame_names_its_slowest_pane_in_the_detail() {
    let over = Over {
        words: "A window frame",
        limit: "0.1 s",
        ms: 103.0,
        own_ms: None,
        step: Some(("draw_frame".into(), 78.0)),
        pane: Some(("Sessions".into(), 70.0)),
    };
    assert_eq!(
        Report::slow(&over).detail.as_deref(),
        Some("It took 103 ms. Slowest step: draw_frame, 78 ms; of it the Sessions pane, 70 ms.")
    );
}

#[test]
fn a_slow_frame_says_how_much_of_the_time_was_its_own_work() {
    let over = Over {
        words: "A window frame",
        limit: "0.1 s",
        ms: 140.7,
        own_ms: Some(9.2),
        step: Some(("tray_menu".into(), 140.7)),
        pane: None,
    };
    let report = Report::slow(&over);
    assert_eq!(
        report.detail.as_deref(),
        Some("It took 141 ms, 9 ms of it the window's own work. Slowest step: tray_menu, 141 ms.")
    );
    assert_eq!(report.message, "A window frame took longer than 0.1 s");
}

#[test]
fn error_after_disk_version_swap_records_started_version() {
    static VERSION_FILE: OnceLock<std::path::PathBuf> = OnceLock::new();
    fn read_disk_version() -> String {
        VERSION_FILE
            .get()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    let dir = fresh_dir("prw-error-started-version");
    let state_dir = StateDir::new(&dir);
    let version_path = dir.join("VERSION");
    std::fs::write(&version_path, "v1.465.0\n").unwrap();
    let _ = VERSION_FILE.set(version_path.clone());

    prw_core::started::Started::keep(read_disk_version);
    Report::release_from(read_disk_version);
    std::fs::write(&version_path, "v1.466.0\n").unwrap();

    let mut report = Report::new("app", "error", "app: panicked on exit");
    report.quiet = true;
    let (record, _) = report.send(&state_dir).expect("error saved");
    assert_eq!(record.version.as_deref(), Some("v1.465.0"));
    let _ = std::fs::remove_dir_all(&dir);
}
