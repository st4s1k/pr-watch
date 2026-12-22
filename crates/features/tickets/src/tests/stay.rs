use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::testhelp::TestDb;
use serde_json::json;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;
use prw_types::fresh_dir;

const MERGED_AT: i64 = 1_762_074_120;
const KEY: &str = "PRJ-1";
const SESSION: &str = "PRJ-1-orders-build";

#[test]
fn a_session_stays_open_the_stay_open_time_after_the_merge() {
    assert!(!stayed(1000, 30, 1000 + 30 * 60 - 1), "not yet");
    assert!(stayed(1000, 30, 1000 + 30 * 60));
    assert!(stayed(1000, 0, 1000), "0 minutes: at once");
}

#[test]
fn only_a_ticket_nobody_owes_a_word_is_settled() {
    assert!(settled("done", true) && settled("done", false));
    assert!(settled("finishing", false), "Finish in Jira off");
    assert!(!settled("finishing", true), "the session owes done");
    assert!(!settled("pr", false), "an open PR keeps its session");
}

fn world(name: &str, finish_in_jira: bool) -> (PathBuf, StateDir, Db, Registry) {
    let path = fresh_dir(&format!("prw-stay-{name}"));
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({"tickets": {"finish_in_jira": finish_in_jira}}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    reg.add(prw_pr::pr::table());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
        ("test", "session:b"),
        ("pr_opened", "session:b"),
        ("merged", "check"),
    ] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, MERGED_AT)
        .unwrap();
    }
    let picture = Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#167",
            MERGED_AT,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
        prw_store::store::params![PR, "orders#167", MERGED_AT],
    ))
    .unwrap();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    (path, dir, conn, reg)
}

#[test]
fn a_session_ends_once_its_pr_merged_and_the_stay_open_time_passed() {
    let (path, dir, mut conn, _reg) = world("passed", false);
    let row = json!({"key": KEY, "mine": true});
    let rows = [&row];

    let mut early_sessions = MockSessions::new();
    early_sessions.expect_end().times(0);
    let programs = MockPrograms::new();
    let lines = Stay {
        state_dir: &dir,
        sessions: &early_sessions,
        programs: &programs,
        now: MERGED_AT + 29 * 60,
    }
    .run(&mut conn, &rows);
    assert!(lines.is_empty(), "{lines:?}");
    assert_ne!(
        Record::get(&conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let lines = Stay {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        now: MERGED_AT + 31 * 60,
    }
    .run(&mut conn, &rows);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        Record::get(&conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_session_that_owes_its_delivery_runs_on_after_the_stay_open_time_until_it_says_done() {
    let (path, dir, mut conn, reg) = world("owes", true);
    let row = json!({"key": KEY, "mine": true});
    let rows = [&row];

    let mut early_sessions = MockSessions::new();
    early_sessions.expect_end().times(0);
    let programs = MockPrograms::new();
    let lines = Stay {
        state_dir: &dir,
        sessions: &early_sessions,
        programs: &programs,
        now: MERGED_AT + 40 * 60,
    }
    .run(&mut conn, &rows);
    assert!(lines.is_empty(), "told to finish: it owes done");
    assert_ne!(
        Record::get(&conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );

    Call {
        tbl: TABLE,
        key: KEY,
        event: "delivered",
        by: "session:b",
        version: None,
        why: Some("done"),
        job_kind: None,
    }
    .send(&mut conn, &reg, MERGED_AT + 40 * 60)
    .unwrap();

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let lines = Stay {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        now: MERGED_AT + 41 * 60,
    }
    .run(&mut conn, &rows);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        Record::get(&conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_session_resumed_for_the_qa_note_stays_until_its_time_is_up() {
    let (path, dir, mut conn, reg) = world("owed-words", true);
    Call {
        tbl: TABLE,
        key: KEY,
        event: "delivered",
        by: "session:b",
        version: None,
        why: Some("done"),
        job_kind: None,
    }
    .send(&mut conn, &reg, MERGED_AT)
    .unwrap();
    let owe = |conn: &Db, late: bool| {
        keep::Keep::on(conn)
            .note_put(
                "story-lines",
                "PRJ-9 owed",
                &json!({"what": "For QA", "ticket": KEY, "since": MERGED_AT, "resumed": true, "late": late})
                    .to_string(),
            )
            .unwrap();
    };
    let row = json!({"key": KEY, "mine": true});
    let run = |conn: &mut Db, ends: usize| {
        let mut sessions = MockSessions::new();
        sessions.expect_end().times(ends).returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        Stay {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            now: MERGED_AT + 41 * 60,
        }
        .run(conn, &[&row])
        .len()
    };
    owe(&conn, false);
    assert_eq!(run(&mut conn, 0), 0, "it writes the note");
    TestDb::hide_note(&conn, "story-lines", "PRJ-9 owed").unwrap();
    assert_eq!(run(&mut conn, 0), 0, "nobody knows who writes");
    owe(&conn, true);
    assert_eq!(run(&mut conn, 1), 1, "its time is up");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
