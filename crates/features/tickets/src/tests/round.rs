use std::path::PathBuf;
use std::sync::Arc;

use mockall::predicate::{eq, function};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_sessions::lane::Direct;
use prw_sessions::record::Record;
use prw_store::chat::Chat;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::*;
use crate::words::Words;

const KEY: &str = "PRJ-3001";
const SESSION: &str = "PRJ-3001-orders-plan";

fn world(name: &str, with_session: bool) -> (PathBuf, StateDir, Db, Arc<Registry>) {
    let path = std::env::temp_dir().join(format!("prw-round-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    if with_session {
        let sid: prw_types::SessionId = SESSION.parse().unwrap();
        let record = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse(KEY),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &record, false).unwrap();
    }
    let (text, questions) = lines(&[
        One {
            question: "Which flag?".into(),
            recommended: "A nullable one".into(),
            why: "Orders may have none".into(),
        },
        One {
            question: "Where is it stored?".into(),
            recommended: String::new(),
            why: String::new(),
        },
    ])
    .unwrap();
    Words {
        session: SESSION,
        key: KEY,
    }
    .ask(&reg, &mut conn, &text, &questions, 100)
    .unwrap();
    (path, dir, conn, Arc::new(reg))
}

fn card(conn: &Db) -> Value {
    let chat = Chat::find_open(conn, &json!({"key": KEY})).unwrap();
    Chat::newest(conn, &chat.id, "ask").unwrap()["fields"]["round"].clone()
}

fn with_run<R>(dir: &StateDir, sends: usize, run: impl FnOnce(&TicketRun<'_>) -> R) -> R {
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_send()
        .times(sends)
        .with(
            eq(sid),
            function(|text: &str| {
                text.contains("Accepted your recommended answer: A nullable one")
            }),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let ticket_run = TicketRun {
        state_dir: dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    run(&ticket_run)
}

#[test]
fn round_press_and_mirror_wire_partial_refused_and_settled_sends() {
    let (path, dir, mut conn, reg) = world("press-wire", true);
    assert_eq!(card(&conn)["open"], true);

    with_run(&dir, 1, |run| {
        Round::press(
            &reg,
            &mut conn,
            run,
            KEY,
            &[json!({"n": 0, "accept": true})],
            120,
        )
        .unwrap();
        assert_eq!(Round::shown(&conn, KEY).unwrap()["left"], 1);
        assert_eq!(card(&conn)["open"], true);

        Round::press(
            &reg,
            &mut conn,
            run,
            KEY,
            &[json!({"n": 1, "text": "In the orders table"})],
            130,
        )
        .unwrap();
        assert_eq!(Round::shown(&conn, KEY), None);
        assert_eq!(Question::asked(&conn, KEY), None);
        assert_eq!(card(&conn)["open"], false);
    });
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    let (path, dir, mut conn, reg) = world("refused", false);
    with_run(&dir, 0, |run| {
        Round::press(
            &reg,
            &mut conn,
            run,
            KEY,
            &[json!({"n": 0, "accept": true})],
            120,
        )
        .unwrap();
        assert!(Round::press(
            &reg,
            &mut conn,
            run,
            KEY,
            &[json!({"n": 1, "text": "In the orders table"})],
            130,
        )
        .is_err());
        assert_eq!(Round::shown(&conn, KEY).unwrap()["left"], 0);
    });
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn reply_at_prompt_keeps_round_open_and_sends_once_after_idle() {
    let (path, dir, mut conn, reg) = world("reply-prompt", true);
    conn.write(|tx| tx.exec("UPDATE sessions SET state = 'waits_for_approval'", []))
        .unwrap();

    with_run(&dir, 1, |run| {
        Round::press(
            &reg,
            &mut conn,
            run,
            KEY,
            &[json!({"n": 0, "accept": true})],
            120,
        )
        .unwrap();
        let chat = Chat::find_open(&conn, &json!({"key": KEY})).unwrap();

        Question::replied_in(&reg, &Direct::on(&mut conn), run, &chat.id, 130).unwrap();
        assert!(Question::asked(&conn, KEY).is_some());

        conn.write(|tx| tx.exec("UPDATE sessions SET state = 'idle'", []))
            .unwrap();
        Question::replied_in(&reg, &Direct::on(&mut conn), run, &chat.id, 140).unwrap();
        Question::replied_in(&reg, &Direct::on(&mut conn), run, &chat.id, 150).unwrap();

        assert_eq!(Question::asked(&conn, KEY), None);
        assert_eq!(card(&conn)["open"], false);
    });
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
