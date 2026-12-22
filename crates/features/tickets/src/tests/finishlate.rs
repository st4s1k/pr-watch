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
use prw_types::fresh_dir;

const BEGAN: i64 = 1_000_000;

fn setup(
    name: &str,
    limit_minutes: Option<u32>,
    session: bool,
) -> (PathBuf, StateDir, Db, Registry) {
    let path = fresh_dir(&format!("prw-finish-{name}"));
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
) -> Vec<String> {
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
    .run(reg, conn)
}

fn step_of(conn: &Db) -> String {
    door::Kept::read(conn, TABLE, "PRJ-1")
        .unwrap()
        .unwrap()
        .state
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

#[test]
fn finish_late_waits_for_the_next_check_while_the_sessions_cannot_be_read() {
    let (path, dir, mut conn, reg) = setup("unread", None, true);
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let lines = run_finish(&dir, &reg, &mut conn, 121, |sessions| {
        sessions.expect_end().times(0);
    });

    assert_eq!(step_of(&conn), "finishing");
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("PRJ-1: not moved to over: its sessions could not be read: "),
        "{lines:?}"
    );

    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions_gone", "sessions").unwrap();
    run_finish(&dir, &reg, &mut conn, 122, |sessions| {
        sessions.expect_end().times(1).returning(|_| Ok(()));
    });

    assert_eq!(step_of(&conn), "over");
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn finish_late_keeps_an_untold_ticket_whose_only_session_cannot_be_read() {
    let (path, dir, mut conn, reg) = setup("untold-unread", None, false);
    crate::runparts::keep_unread_session(&conn, "PRJ-1-unread", "PRJ-1");

    run_finish(&dir, &reg, &mut conn, 1, |sessions| {
        sessions.expect_end().times(0);
    });

    assert_eq!(step_of(&conn), "finishing");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn finish_late_reports_nothing_while_the_note_of_its_report_cannot_be_read() {
    let (path, dir, mut conn, reg) = setup("unread-note", None, true);
    keep::Keep::on(&conn)
        .note_put(LATE_KIND, "PRJ-1", &BEGAN.to_string())
        .unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE serve SET value = x'ff' WHERE name LIKE '%' || ?1 || '%'",
            [LATE_KIND],
        )
    })
    .unwrap();

    let lines = run_finish(&dir, &reg, &mut conn, 121, |sessions| {
        sessions.expect_end().times(0);
    });

    assert_eq!(step_of(&conn), "finishing");
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("PRJ-1: not moved to over: its late note could not be read: "),
        "{lines:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn finish_late_keeps_a_ticket_whose_ended_session_cannot_be_read_until_its_limit() {
    let (path, dir, mut conn, reg) = setup("told-damaged", None, true);
    let id = "PRJ-1-build";
    Record::set_state(
        &mut conn,
        &id.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();
    crate::runparts::damage_session(&conn, id);
    let lines_at = |conn: &mut Db, minutes| {
        run_finish(&dir, &reg, conn, minutes, |sessions| {
            sessions.expect_end().times(0);
        })
    };

    let lines = lines_at(&mut conn, 1);

    assert_eq!(step_of(&conn), "finishing");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("PRJ-1: not moved to over: its sessions could not be read: "),
        "{lines:?}"
    );

    crate::runparts::mend_session(&conn, id);
    assert_eq!(lines_at(&mut conn, 119), Vec::<String>::new());
    assert_eq!(step_of(&conn), "finishing");
    lines_at(&mut conn, 121);
    assert_eq!(step_of(&conn), "over");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
