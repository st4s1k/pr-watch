use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::table::Limit;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::door::Call;

use super::*;
use crate::step::Step;

const BEGAN: i64 = 1_000_000;

fn setup(
    name: &str,
    limit_minutes: Option<u32>,
    session: bool,
) -> (PathBuf, StateDir, Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-finish-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    let mut table = table_of::<Step>();
    if let Some(minutes) = limit_minutes {
        for state in &mut table.states {
            if state.id == "finishing" {
                state.limit = Some(Limit::send(minutes, "late"));
            }
        }
    }
    let mut reg = Registry::default();
    reg.add(table);
    let picture = Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#167",
            BEGAN,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    if session {
        let sid: prw_types::SessionId = "PRJ-1-build".parse().unwrap();
        let record = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse("PRJ-1"),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &record, false).unwrap();
    }
    for (event, by) in [
        ("plan", "session:PRJ-1-build"),
        ("written", "session:PRJ-1-build"),
        ("build_it", "you"),
        ("test", "session:PRJ-1-build"),
        ("pr_opened", "session:PRJ-1-build"),
        ("merged", "check"),
    ] {
        Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, BEGAN)
        .unwrap();
    }
    (path, dir, conn, reg)
}

fn run_finish(
    dir: &StateDir,
    reg: &Registry,
    conn: &mut Db,
    minutes: i64,
    configure: impl FnOnce(&mut MockSessions),
) {
    let mut sessions = MockSessions::new();
    configure(&mut sessions);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    FinishLate {
        state_dir: dir,
        sessions: &sessions,
        programs: &programs,
        now: BEGAN + minutes * 60,
    }
    .run(reg, conn);
}

#[test]
fn finish_late_wires_session_close_error_report_table_limit_and_no_session_move() {
    let (path, dir, mut conn, reg) = setup("overdue", None, true);
    run_finish(&dir, &reg, &mut conn, 119, |sessions| {
        sessions.expect_end().times(0);
    });
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());

    let sid: prw_types::SessionId = "PRJ-1-build".parse().unwrap();
    run_finish(&dir, &reg, &mut conn, 121, move |sessions| {
        sessions
            .expect_end()
            .times(1)
            .with(eq(sid))
            .returning(|_| Ok(()));
    });
    let errors = prw_errors::Record::list(&conn, false).unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("after PR #167 merged"));
    assert_eq!(
        errors[0].detail.as_deref(),
        Some("It did not say `step PRJ-1 done` within 2 hours of the merge.")
    );
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-1")
            .unwrap()
            .unwrap()
            .state,
        "over"
    );

    run_finish(&dir, &reg, &mut conn, 122, |sessions| {
        sessions.expect_end().times(0);
    });
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn finish_late_honors_table_limit_minutes() {
    let (path, dir, mut conn, reg) = setup("limit", Some(30), true);
    run_finish(&dir, &reg, &mut conn, 29, |sessions| {
        sessions.expect_end().times(0);
    });
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-1")
            .unwrap()
            .unwrap()
            .state,
        "finishing"
    );
    run_finish(&dir, &reg, &mut conn, 31, |sessions| {
        sessions.expect_end().returning(|_| Ok(()));
    });
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-1")
            .unwrap()
            .unwrap()
            .state,
        "over"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn finish_late_moves_untold_ticket_over_without_error() {
    let (path, dir, mut conn, reg) = setup("no-sess", None, false);
    run_finish(&dir, &reg, &mut conn, 1, |sessions| {
        sessions.expect_end().times(0);
    });
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-1")
            .unwrap()
            .unwrap()
            .why,
        "no session of PR Watch's is on it"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
