use super::*;
use prw_core::store;

fn conn(name: &str) -> (Connection, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("prw-watchlog-{}-{name}", std::process::id()));
    (store::open(&dir.join("pr-watch.db")).unwrap(), dir)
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
    let shown = WatchLog::read(&conn, "s").lines();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].ends_with(&format!("ok ×4 since {}", Entry::hour(0))),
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
    assert_eq!(log.lines().len(), 3);
    assert_eq!(
        log.newest().unwrap(),
        format!(
            "{} · working · silent 0 min · build · ok",
            Entry::hour(1200)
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
    let shown = WatchLog::read(&conn, "s").lines();
    assert_eq!(shown.len(), 20);
    assert!(shown[0].contains("step 10") && shown[19].contains("step 29"));
    drop(std::fs::remove_dir_all(dir));
}
