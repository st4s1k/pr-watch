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

const LIMIT: i64 = 2 * 3600;
const BEGAN: i64 = 1_000_000;

#[test]
fn a_stay_is_late_after_its_limit_once_and_not_when_old() {
    assert!(!due(0, LIMIT - 1, LIMIT, None), "not yet");
    assert!(due(0, LIMIT, LIMIT, None));
    assert!(
        !due(0, LIMIT + 60, LIMIT, Some(0)),
        "this stay was reported"
    );
    assert!(
        due(100, LIMIT + 100, LIMIT, Some(0)),
        "a later stay is a new one"
    );
    assert!(
        !due(0, LIMIT + LATE_STALE + 1, LIMIT, None),
        "an old stay is left alone"
    );
}

#[test]
fn a_stay_left_over_a_weekend_asleep_is_still_reported() {
    let weekend = 3 * clock::DAY;
    prw_types::uncounted::paused(true, 0);
    prw_types::uncounted::paused(false, weekend);
    assert!(
        due(0, weekend + LIMIT + 60, LIMIT, None),
        "the sleep is not waiting"
    );
    assert!(
        !due(0, weekend + LIMIT + LATE_STALE + 1, LIMIT, None),
        "an old stay is old in awake time too"
    );
}

fn setup(
    name: &str,
    limit_minutes: Option<u32>,
    session: bool,
) -> (PathBuf, StateDir, Connection, Registry) {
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

fn finishing(minutes: i64, name: &str, session: bool) -> door::Kept {
    let (path, dir, mut conn, reg) = setup(name, Some(30), session);
    let mut sessions = MockSessions::new();
    sessions.expect_end().returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    FinishLate {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        jira: None,
        now: BEGAN + minutes * 60,
    }
    .run(&reg, &mut conn);
    let kept = door::Kept::read(&conn, TABLE, "PRJ-1").unwrap().unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    kept
}

#[test]
fn finishing_with_no_session_ever_goes_over_and_asks_no_model() {
    let kept = finishing(1, "never", false);
    assert_eq!(kept.state, "over");
    assert_eq!(kept.why, "no session of PR Watch's is on it");
}

#[test]
fn finishing_goes_over_at_the_tables_number() {
    assert_eq!(finishing(29, "early", true).state, "finishing");
    assert_eq!(finishing(31, "late", true).state, "over");
}

#[test]
fn a_session_that_did_not_say_done_in_two_hours_is_one_error_ends_and_the_step_is_over() {
    let (path, dir, mut conn, reg) = setup("two-hours", None, true);

    let mut early_sessions = MockSessions::new();
    early_sessions.expect_end().times(0);
    let programs = MockPrograms::new();
    FinishLate {
        state_dir: &dir,
        sessions: &early_sessions,
        programs: &programs,
        jira: None,
        now: BEGAN + 119 * 60,
    }
    .run(&reg, &mut conn);
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
    assert_ne!(
        Record::get(&conn, &"PRJ-1-build".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-1-build".parse().unwrap();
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
    FinishLate {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        jira: None,
        now: BEGAN + 121 * 60,
    }
    .run(&reg, &mut conn);

    let errors = prw_errors::Record::list(&conn, false).unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0]
            .message
            .contains("PRJ-1: its session did not finish the delivery after PR #167 merged"),
        "{}",
        errors[0].message
    );
    assert_eq!(
        Record::get(&conn, &"PRJ-1-build".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-1")
            .unwrap()
            .unwrap()
            .state,
        "over"
    );

    let mut next_sessions = MockSessions::new();
    next_sessions.expect_end().times(0);
    FinishLate {
        state_dir: &dir,
        sessions: &next_sessions,
        programs: &programs,
        jira: None,
        now: BEGAN + 122 * 60,
    }
    .run(&reg, &mut conn);
    assert_eq!(prw_errors::Record::list(&conn, false).unwrap().len(), 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_at_finishing_with_no_plan_or_build_session_is_over_at_the_next_check_with_no_error() {
    let (path, dir, mut conn, reg) = setup("no-session", None, false);
    let mut sessions = MockSessions::new();
    sessions.expect_end().times(0);
    let programs = MockPrograms::new();

    FinishLate {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        jira: None,
        now: BEGAN + 60,
    }
    .run(&reg, &mut conn);
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-1")
            .unwrap()
            .unwrap()
            .state,
        "over"
    );

    FinishLate {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        jira: None,
        now: BEGAN + 125 * 60,
    }
    .run(&reg, &mut conn);
    assert!(prw_errors::Record::list(&conn, false).unwrap().is_empty());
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
