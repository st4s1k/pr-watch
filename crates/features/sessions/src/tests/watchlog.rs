use super::*;
use prw_store::store;

fn conn(name: &str) -> (Db, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("prw-watchlog-{}-{name}", std::process::id()));
    (store::open(&dir.join("pr-watch.db")).unwrap(), dir)
}

fn local(stamp: &str) -> i64 {
    let at = prw_types::clock::parse(stamp).unwrap();
    at - prw_types::clock::local_offset(at)
}

fn ok(at: i64) -> Entry {
    Entry::new(at, "working", 0, "build", "")
}

#[test]
fn equal_lines_fold_to_ok_times_n() {
    let (mut conn, dir) = conn("fold");
    for minute in 0..4 {
        ok(minute * 600).keep(&mut conn, "s");
    }
    let shown = WatchLog::read(&conn, "s").lines(0);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].ends_with(&format!("ok ×4 since {}", Entry::when(0, 0))),
        "{shown:?}"
    );
    assert!(
        shown[0].contains("working · silent 0 min · build"),
        "{shown:?}"
    );
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn a_move_is_its_own_line_and_the_next_ok_starts_again() {
    let (mut conn, dir) = conn("moves");
    ok(0).keep(&mut conn, "s");
    Entry::new(600, "working", 16, "build", "told: silent").keep(&mut conn, "s");
    ok(1200).keep(&mut conn, "s");
    let log = WatchLog::read(&conn, "s");
    assert_eq!(log.lines(1200).len(), 3);
    assert_eq!(
        log.newest(1200).unwrap(),
        format!(
            "{} · working · silent 0 min · build · ok",
            Entry::when(1200, 1200)
        )
    );
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn it_holds_20_lines() {
    let (mut conn, dir) = conn("cap");
    for number in 0..30 {
        let step = format!("step {number}");
        Entry::new(number * 600, "working", 0, &step, "").keep(&mut conn, "s");
    }
    let shown = WatchLog::read(&conn, "s").lines(0);
    assert_eq!(shown.len(), 20);
    assert!(shown[0].contains("step 10") && shown[19].contains("step 29"));
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn a_line_of_yesterday_starts_with_its_day() {
    let (mut conn, dir) = conn("yesterday");
    ok(local("2026-11-11T21:26:00Z")).keep(&mut conn, "s");
    let log = WatchLog::read(&conn, "s");
    let today = log.newest(local("2026-11-11T23:00:00Z")).unwrap();
    assert!(today.starts_with("21:26 · "), "{today}");
    let later = log.newest(local("2026-11-12T00:05:00Z")).unwrap();
    assert!(later.starts_with("11-11 21:26 · "), "{later}");
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn a_second_start_writes_started() {
    let (mut conn, dir) = conn("starts");
    let first = local("2026-11-12T09:00:00Z");
    let second = local("2026-11-12T12:08:00Z");
    WatchLog::started(&mut conn, "s", first);
    WatchLog::started(&mut conn, "s", second);
    let shown = WatchLog::read(&conn, "s").lines(second);
    assert_eq!(shown, ["09:00 started", "12:08 started"]);
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn equal_lines_around_a_start_do_not_fold() {
    let (mut conn, dir) = conn("around");
    let at = local("2026-11-12T09:00:00Z");
    ok(at).keep(&mut conn, "s");
    WatchLog::started(&mut conn, "s", at + 600);
    ok(at + 1200).keep(&mut conn, "s");
    let shown = WatchLog::read(&conn, "s").lines(at + 1200);
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown.iter().all(|line| !line.contains("×")), "{shown:?}");
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn equal_lines_across_midnight_do_not_fold() {
    let (mut conn, dir) = conn("midnight");
    let before = local("2026-11-11T23:55:00Z");
    let after = local("2026-11-12T00:05:00Z");
    ok(before).keep(&mut conn, "s");
    ok(after).keep(&mut conn, "s");
    let shown = WatchLog::read(&conn, "s").lines(after);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown[0].starts_with("11-11 23:55 · "), "{shown:?}");
    assert!(shown[1].starts_with("00:05 · "), "{shown:?}");
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn a_long_silence_reads_in_hours_days_and_weeks() {
    for (minutes, words) in [
        (0, "0 min"),
        (29, "29 min"),
        (60, "1 h"),
        (3 * 24 * 60, "3 d"),
        (9 * 24 * 60, "1 w"),
    ] {
        let line = Entry::new(0, "working", minutes, "build", "").line(0);
        assert!(
            line.contains(&format!(" · silent {words} · ")),
            "{minutes}: {line}"
        );
    }
}
