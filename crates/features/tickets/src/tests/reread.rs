use prw_core::door::Call;
use prw_core::session::Kind;
use prw_core::state::table_of;
use prw_core::store;
use prw_sessions::record::Record;

use super::*;
use crate::step::Step;

const BEGAN: i64 = 1_000_000;
const KEY: &str = "PRJ-1";

/// A ticket in the step `state` since `BEGAN`, with the session `session` of the kind its owner is: `live` or ended,
/// none when it is `None`. `run` at `BEGAN + minutes`: the lines it gave, and the step and the why of the last move
/// after it (a second `run` follows when `twice`).
fn read_after(
    name: &str,
    state: Step,
    session: Option<&str>,
    minutes: i64,
    twice: bool,
) -> (Vec<String>, String, String) {
    let path = std::env::temp_dir().join(format!("prw-step-reread-{}-{name}", std::process::id()));
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    if let Some(state) = session {
        let record = Record {
            id: format!("{KEY}-build"),
            kind: Kind::Build,
            key: KEY.into(),
            host: format!("{KEY}-build"),
            ..Record::default()
        };
        Record::claim(&mut conn, &record, false).unwrap();
        if state == "ended" {
            conn.execute("UPDATE sessions SET state = 'ended'", [])
                .unwrap();
        }
    }
    let mut events = vec![("plan", "session:PRJ-1-build")];
    if state == Step::Build {
        events.extend([("written", "session:PRJ-1-build"), ("build_it", "you")]);
    }
    for (event, by) in events {
        let call = Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, BEGAN).unwrap();
    }
    let now = BEGAN + minutes * 60;
    let mut lines = Reread {
        state_dir: &dir,
        now,
    }
    .run(&reg, &mut conn);
    if twice {
        lines = Reread {
            state_dir: &dir,
            now: now + 60,
        }
        .run(&reg, &mut conn);
    }
    let kept = door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
    drop(std::fs::remove_dir_all(path));
    (lines, kept.state, kept.why)
}

#[test]
fn a_plan_step_with_no_session_ever_is_stopped_at_its_limit() {
    let (lines, state, why) = read_after("never", Step::Plan, None, 61, false);
    assert_eq!(state, "stopped");
    assert!(
        why.contains("no plan or build session was ever on it"),
        "{why}"
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with("moved to stopped"), "{lines:?}");
}

#[test]
fn a_step_whose_session_lives_is_not_moved() {
    let (lines, state, _) = read_after("lives", Step::Build, Some("live"), 80, false);
    assert_eq!(state, "build");
    assert!(
        lines[0].contains("its build session PRJ-1-build lives, Jira still says yours, not done"),
        "{lines:?}"
    );
}

#[test]
fn a_step_whose_session_ended_is_named_and_not_moved() {
    let (lines, state, _) = read_after("ended", Step::Build, Some("ended"), 80, false);
    assert_eq!(state, "build");
    assert!(
        lines[0].contains("its build session ended and none lives"),
        "{lines:?}"
    );
}

#[test]
fn two_checks_past_the_limit_read_once() {
    let (lines, state, _) = read_after("twice", Step::Build, Some("live"), 80, true);
    assert_eq!(state, "build");
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn a_step_before_its_limit_is_not_read() {
    let (lines, state, _) = read_after("early", Step::Plan, None, 59, false);
    assert_eq!(state, "plan");
    assert!(lines.is_empty(), "{lines:?}");
}
