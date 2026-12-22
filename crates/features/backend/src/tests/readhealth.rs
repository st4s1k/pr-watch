use prw_core::log;
use prw_store::store::{self, Store};
use prw_types::clock;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;

use super::*;

struct Open {
    source: String,
    message: String,
    detail: Option<String>,
    fix_hint: Option<String>,
    recovered_at: Option<i64>,
}

fn rows(state: &StateDir) -> Vec<Open> {
    let conn = store::open(&state.db()).unwrap();
    conn.rx()
        .query_map(
            "SELECT source, message, detail, fix_hint, recovered_at FROM errors ORDER BY source",
            [],
            |row| {
                Ok(Open {
                    source: row.get(0)?,
                    message: row.get(1)?,
                    detail: row.get(2)?,
                    fix_hint: row.get(3)?,
                    recovered_at: row.get(4)?,
                })
            },
        )
        .unwrap()
}

fn state(name: &str) -> StateDir {
    let state = StateDir::new(fresh_dir(&format!("prw-readhealth-{name}")));
    drop(Store::open_app(&state).unwrap());
    state
}

fn state_that_does_not_open(name: &str) -> StateDir {
    let state = StateDir::new(fresh_dir(&format!("prw-readhealth-{name}")));
    std::fs::create_dir_all(state.db()).unwrap();
    state
}

#[test]
fn a_fault_the_database_cannot_keep_answers_so_and_its_reason_is_in_the_log() {
    let state = state_that_does_not_open("closed");
    let (kept, lines) = log::captured(|| ReadHealth::Failing("no reason".into()).tell(&state));
    assert!(!kept);
    assert_eq!(
        lines,
        ["page reader: the page could not be read: no reason; it could not be put in Errors either"]
    );
}

#[test]
fn a_fault_the_database_keeps_answers_so_and_its_reason_is_in_the_log() {
    let state = state("kept");
    clock::fix(&clock::stamp(1_800_000_000));
    let (kept, lines) = log::captured(|| ReadHealth::Failing("no reason".into()).tell(&state));
    assert!(kept);
    assert_eq!(
        lines,
        ["page reader: the page could not be read: no reason"]
    );
    let rows = rows(&state);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].detail.as_deref(), Some("no reason"));
    assert_eq!(rows[0].recovered_at, None);
}

#[test]
fn an_outage_logs_once_and_leaves_one_record_once_the_database_opens() {
    let state = state_that_does_not_open("outage");
    clock::fix(&clock::stamp(1_800_000_000));
    let (kept, lines) = log::captured(|| {
        let first = ReadHealth::Failing("second read".into()).tell(&state);
        let third = ReadHealth::StillFailing("third read".into()).tell(&state);
        std::fs::remove_dir(state.db()).unwrap();
        drop(Store::open_app(&state).unwrap());
        let fourth = ReadHealth::StillFailing("fourth read".into()).tell(&state);
        [first, third, fourth]
    });
    assert_eq!(kept, [false, false, true]);
    assert_eq!(
        lines,
        ["page reader: the page could not be read: second read; it could not be put in Errors either"]
    );
    let rows = rows(&state);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].detail.as_deref(), Some("fourth read"));
    assert_eq!(rows[0].recovered_at, None);
}

#[test]
fn two_faults_leave_one_open_record_with_the_last_reason() {
    let state = state("two");
    clock::fix(&clock::stamp(1_800_000_000));
    ReadHealth::Failing("no such table: sessions".into()).tell(&state);
    ReadHealth::Failing("database is locked".into()).tell(&state);
    let rows = rows(&state);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, "page-read");
    assert_eq!(
        rows[0].message,
        "The window could not read its page from the database"
    );
    assert_eq!(rows[0].detail.as_deref(), Some("database is locked"));
    assert_eq!(
        rows[0].fix_hint.as_deref(),
        Some("It is read again at the next change.")
    );
    assert_eq!(rows[0].recovered_at, None);
}

#[test]
fn works_again_marks_the_open_record_recovered() {
    let state = state("works");
    clock::fix(&clock::stamp(1_800_000_000));
    ReadHealth::Failing("database is locked".into()).tell(&state);
    clock::fix(&clock::stamp(1_800_000_060));
    ReadHealth::Works.tell(&state);
    let rows = rows(&state);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].recovered_at, Some(1_800_000_060));
}

#[test]
fn works_again_with_nothing_to_clear_changes_no_row() {
    let state = state("nothing");
    clock::fix(&clock::stamp(1_800_000_000));
    ReadHealth::Failing("database is locked".into()).tell(&state);
    ReadHealth::Works.tell(&state);
    prw_errors::Report::new("watcher", "error", "The check could not start").send(&state);
    clock::fix(&clock::stamp(1_800_000_600));
    ReadHealth::Works.tell(&state);
    let rows = rows(&state);
    let recovered: Vec<_> = rows
        .iter()
        .map(|row| (row.source.as_str(), row.recovered_at))
        .collect();
    assert_eq!(
        recovered,
        [("page-read", Some(1_800_000_000)), ("watcher", None)]
    );
}
