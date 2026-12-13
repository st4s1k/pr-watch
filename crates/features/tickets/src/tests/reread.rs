use prw_types::statedir::StateDir;
use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::store;

use super::*;
use crate::step::Step;

const BEGAN: i64 = 1_000_000;
const KEY: &str = "PRJ-1";

fn setup(name: &str, state: Step, session: Option<&str>) -> (PathBuf, StateDir, Db, Registry) {
    std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");
    let path = std::env::temp_dir().join(format!("prw-step-reread-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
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
    (path, dir, conn, reg)
}

fn read_after(
    name: &str,
    state: Step,
    session: Option<&str>,
    minutes: i64,
    twice: bool,
) -> (Vec<String>, String, String) {
    let (path, dir, mut conn, reg) = setup(name, state, session);
    let sessions = MockSessions::new();
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let now = BEGAN + minutes * 60;
    let mut lines = Reread {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        now,
    }
    .run(&reg, &mut conn);
    if twice {
        lines = Reread {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
            now: now + 60,
        }
        .run(&reg, &mut conn);
    }
    let kept = door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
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

#[test]
fn a_late_step_whose_session_ended_gets_one_look() {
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
    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));

    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let first = Reread {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        now: BEGAN + 80 * 60,
    }
    .run(&reg, &mut conn);
    assert!(first[0].contains("the watch looks at it"), "{first:?}");
    let watches = |conn: &Db| {
        Record::all(conn)
            .unwrap()
            .into_iter()
            .filter(|one| one.kind == Kind::Watch)
            .count()
    };
    assert_eq!(watches(&conn), 1);

    let second = Reread {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        now: BEGAN + 120 * 60,
    }
    .run(&reg, &mut conn);
    assert!(second.is_empty(), "one look a stay: {second:?}");
    assert_eq!(watches(&conn), 1);
    assert_ne!(
        door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap().state,
        "stopped"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_step_no_session_was_ever_on_is_stopped_and_the_watch_is_not_asked() {
    let (path, dir, mut conn, reg) = setup("no-watch", Step::Build, None);
    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();

    Reread {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        now: BEGAN + 80 * 60,
    }
    .run(&reg, &mut conn);

    assert_eq!(
        door::Kept::read(&conn, TABLE, KEY).unwrap().unwrap().state,
        "stopped"
    );
    let watches = Record::all(&conn)
        .unwrap()
        .into_iter()
        .filter(|one| one.kind == Kind::Watch)
        .count();
    assert_eq!(watches, 0);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
