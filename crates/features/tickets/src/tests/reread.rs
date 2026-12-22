use prw_types::statedir::StateDir;
use std::path::PathBuf;

use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::store;

use super::*;
use crate::flow::Flow;
use crate::gone::tests::Jira;
use crate::question::{Question, QuestionEvent};
use crate::runparts::RunParts;
use crate::step::Step;
use prw_types::fresh_dir;

const BEGAN: i64 = 1_000_000;
const KEY: &str = "PRJ-1";

fn setup(name: &str, state: Step, session: Option<&str>) -> (PathBuf, StateDir, Db, Registry) {
    std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");
    let path = fresh_dir(&format!("prw-step-reread-{name}"));
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    if let Some(state) = session {
        let sid: prw_types::SessionId = format!("{KEY}-build").parse().unwrap();
        let record = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse(KEY),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &record, false).unwrap();
        if state == "ended" {
            conn.write(|tx| tx.exec("UPDATE sessions SET state = 'ended'", []))
                .unwrap();
        }
    }
    let mut events = vec![("plan", "session:PRJ-1-build")];
    if state == Step::Build {
        events.extend([("written", "session:PRJ-1-build"), ("build_it", "you")]);
    }
    for (event, by) in events {
        Call {
            tbl: TABLE,
            key: KEY,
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

fn run_reread(
    dir: &StateDir,
    reg: &Registry,
    conn: &mut Db,
    minutes: i64,
    find_claude: bool,
    setup_sessions: impl FnOnce(&mut MockSessions),
) -> Vec<String> {
    let mut parts = RunParts::new();
    setup_sessions(&mut parts.sessions);
    parts.programs.expect_find().returning(move |name| {
        (find_claude && name == "claude").then(|| PathBuf::from("/fake/claude"))
    });
    Reread {
        run: &parts.run(dir, None),
        now: BEGAN + minutes * 60,
    }
    .run(reg, conn)
}

#[test]
fn reread_stops_idle_plan_keeps_live_dedups_and_watches_ended_once() {
    let (path, dir, mut conn, reg) = setup("early-never", Step::Plan, None);
    assert_eq!(
        run_reread(&dir, &reg, &mut conn, 59, false, |_| {}),
        Vec::<String>::new()
    );
    let lines = run_reread(&dir, &reg, &mut conn, 61, false, |s| {
        s.expect_start().times(0);
    });
    assert_eq!(lines.len(), 1);
    assert!(lines[0].ends_with("moved to stopped"));
    assert_eq!(
        door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap().state,
        "stopped"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn reread_keeps_live_session_and_reads_once_per_stay() {
    let (path, dir, mut conn, reg) = setup("lives-twice", Step::Build, Some("live"));
    let first = run_reread(&dir, &reg, &mut conn, 80, false, |_| {});
    assert!(first[0].contains("its build session PRJ-1-build lives"));
    assert_eq!(
        run_reread(&dir, &reg, &mut conn, 81, false, |_| {}),
        Vec::<String>::new()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn reread_wakes_watch_once_for_ended_session() {
    let (path, dir, mut conn, reg) = setup("watch-once", Step::Build, Some("ended"));
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let skill = dir.session_skills().join("skills/prw-session-watch");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: prw-session-watch\n---\n",
    )
    .unwrap();
    let first = run_reread(&dir, &reg, &mut conn, 80, true, |s| {
        s.expect_start().times(1).returning(|_, _, _, _| Ok(()));
    });
    assert!(
        first[0].contains("its build session ended") && first[0].contains("the watch looks at it")
    );
    assert_eq!(
        run_reread(&dir, &reg, &mut conn, 120, true, |s| {
            s.expect_start().times(0);
        }),
        Vec::<String>::new()
    );
    let watches = Record::all(&conn)
        .unwrap()
        .into_iter()
        .filter(|one| one.kind == Kind::Watch)
        .count();
    assert_eq!(watches, 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_a_teammate_has_wakes_no_watch_at_its_old_steps_limit() {
    let (path, dir, mut conn, reg) = setup("teammates", Step::Build, Some("ended"));
    let parts = RunParts::new();
    for minutes in [1, 2] {
        let board = Jira::Teammates.asked_once_for(1);
        Flow {
            run: &parts.run(&dir, Some(&board)),
            reg: &reg,
            now: BEGAN + minutes * 60,
        }
        .follow(&mut conn, &serde_json::json!({"meId": "me", "rows": []}));
    }

    let lines = run_reread(&dir, &reg, &mut conn, 80, true, |s| {
        s.expect_start().times(0);
    });

    assert_eq!(lines, Vec::<String>::new());
    assert!(Record::all(&conn)
        .unwrap()
        .iter()
        .all(|one| one.kind != Kind::Watch));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn reread_leaves_a_step_whose_question_waits_for_you() {
    let (path, dir, mut conn, mut reg) = setup("asked", Step::Build, Some("ended"));
    reg.add(crate::question::table());
    Question::advance(
        &reg,
        &mut conn,
        KEY,
        QuestionEvent::Ask,
        Who::ANY_SESSION,
        BEGAN + 20 * 60,
    )
    .unwrap();
    let lines = run_reread(&dir, &reg, &mut conn, 80, true, |s| {
        s.expect_start().times(0);
    });
    assert_eq!(lines, Vec::<String>::new());
    let step = door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
    assert_eq!(step.state, "build");
    assert!(!step.parked);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_whose_ended_session_cannot_be_read_neither_stops_nor_wakes_the_watch() {
    let (path, dir, mut conn, reg) = setup("damaged", Step::Plan, Some("ended"));
    let id = format!("{KEY}-build");
    crate::runparts::damage_session(&conn, &id);

    let lines = run_reread(&dir, &reg, &mut conn, 61, true, |s| {
        s.expect_start().times(0);
    });

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("PRJ-1: read again at its limit: its sessions could not be read: "),
        "{lines:?}"
    );
    assert_eq!(
        door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap().state,
        "plan"
    );

    crate::runparts::mend_session(&conn, &id);
    let lines = run_reread(&dir, &reg, &mut conn, 62, false, |_| {});

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("its build session ended and none lives"),
        "{lines:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
