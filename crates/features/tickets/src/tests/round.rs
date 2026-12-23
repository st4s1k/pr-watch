use std::path::PathBuf;
use std::sync::Arc;

use mockall::predicate::{eq, function};
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_sessions::lane::Direct;
use prw_sessions::record::Record;
use prw_store::chat::Chat;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::*;
use crate::runparts::RunParts;
use crate::words::Words;
use prw_types::fresh_dir;

const KEY: &str = "PRJ-3001";
const SESSION: &str = "PRJ-3001-orders-plan";

fn world(name: &str, with_session: bool) -> (PathBuf, StateDir, Db, Arc<Registry>) {
    let path = fresh_dir(&format!("prw-round-{name}"));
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
    let chat = Chat::find_open(conn, &json!({"key": KEY}))
        .unwrap()
        .unwrap();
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
    let parts = RunParts {
        sessions,
        ..RunParts::new()
    };
    let ticket_run = parts.run(dir, None);
    run(&ticket_run)
}

#[test]
fn round_press_and_mirror_wire_partial_refused_and_settled_sends() {
    let (path, dir, mut conn, reg) = world("press-wire", true);
    assert_eq!(card(&conn)["open"], true);

    with_run(&dir, 1, |run| {
        Round::press_in(
            &reg,
            &Direct::on(&mut conn),
            run,
            KEY,
            &[json!({"n": 0, "accept": true})],
            120,
        )
        .unwrap();
        assert_eq!(Round::shown(&conn, KEY).unwrap()["left"], 1);
        assert_eq!(card(&conn)["open"], true);

        Round::press_in(
            &reg,
            &Direct::on(&mut conn),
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
        Round::press_in(
            &reg,
            &Direct::on(&mut conn),
            run,
            KEY,
            &[json!({"n": 0, "accept": true})],
            120,
        )
        .unwrap();
        assert!(Round::press_in(
            &reg,
            &Direct::on(&mut conn),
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

struct AskedMeanwhile<'a> {
    conn: std::cell::RefCell<&'a mut Db>,
    reg: Arc<Registry>,
    asked: std::cell::Cell<bool>,
}

impl prw_sessions::lane::Lane for AskedMeanwhile<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        Ok(job(&self.conn.borrow()))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        let mut conn = self.conn.borrow_mut();
        if !self.asked.replace(true) {
            let words = Words {
                session: SESSION,
                key: KEY,
            };
            words
                .unask(&self.reg, &mut conn, "a better question", 125)
                .unwrap();
            let (text, questions) = lines(&[One {
                question: "Which table?".into(),
                recommended: "orders".into(),
                why: String::new(),
            }])
            .unwrap();
            words
                .ask(&self.reg, &mut conn, &text, &questions, 126)
                .unwrap();
        }
        Ok(job(&mut conn))
    }
}

#[test]
fn marks_for_a_round_the_session_replaced_are_refused_and_the_new_round_stays() {
    let (path, dir, mut conn, reg) = world("stale", true);
    let old = Question::asked(&conn, KEY).unwrap();

    let said = with_run(&dir, 0, |run| {
        let lane = AskedMeanwhile {
            conn: std::cell::RefCell::new(&mut conn),
            reg: Arc::clone(&reg),
            asked: std::cell::Cell::new(false),
        };
        Round::press_in(
            &reg,
            &lane,
            run,
            KEY,
            &[
                json!({"n": 0, "accept": true}),
                json!({"n": 1, "text": "In the orders table"}),
            ],
            130,
        )
    });

    assert!(matches!(said, Err(Error::Stale)));
    let asked = Question::asked(&conn, KEY).unwrap();
    assert_ne!(asked, old);
    assert!(asked.contains("Which table?"));
    let shown = Round::shown(&conn, KEY).unwrap();
    assert_eq!(shown["left"], 1);
    assert_eq!(card(&conn)["open"], true);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn reply_at_prompt_keeps_round_open_and_sends_once_after_idle() {
    let (path, dir, mut conn, reg) = world("reply-prompt", true);
    conn.write(|tx| tx.exec("UPDATE sessions SET state = 'waits_for_approval'", []))
        .unwrap();

    with_run(&dir, 1, |run| {
        Round::press_in(
            &reg,
            &Direct::on(&mut conn),
            run,
            KEY,
            &[json!({"n": 0, "accept": true})],
            120,
        )
        .unwrap();
        let chat = Chat::find_open(&conn, &json!({"key": KEY}))
            .unwrap()
            .unwrap();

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

#[test]
fn answering_a_round_unparks_a_parked_ticket() {
    let (path, dir, mut conn, reg) = world("unpark", true);
    prw_store::door::Call {
        tbl: crate::flow::TABLE,
        key: KEY,
        event: "read",
        by: "you",
        version: None,
        why: Some("read"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 90)
    .unwrap();
    prw_store::door::ParkedLine {
        tbl: crate::flow::TABLE,
        key: KEY,
        line: "the watch looked at it 3 times",
    }
    .park(&mut conn)
    .unwrap();
    assert!(Ticket::of(&conn, KEY).is_parked());

    with_run(&dir, 1, |run| {
        Round::press_in(
            &reg,
            &Direct::on(&mut conn),
            run,
            KEY,
            &[
                json!({"n": 0, "accept": true}),
                json!({"n": 1, "text": "In the orders table"}),
            ],
            130,
        )
        .unwrap();
    });

    assert!(!Ticket::of(&conn, KEY).is_parked());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
