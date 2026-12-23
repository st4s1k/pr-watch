use std::path::PathBuf;

use std::sync::Arc;

use mockall::predicate::eq;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_sessions::lane::Direct;
use prw_sessions::record::Record;
use prw_store::store;

use super::*;
use crate::runparts::RunParts;
use crate::words::Words;
use prw_types::fresh_dir;

const KEY: &str = "PRJ-7199";
const SESSION: &str = "PRJ-7199-plan";

fn world(name: &str) -> (PathBuf, StateDir, Db, Arc<Registry>) {
    let path = fresh_dir(&format!("prw-answer-{name}"));
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    Words {
        session: SESSION,
        key: KEY,
    }
    .ask(&reg, &mut conn, "Which flag?", &[], 100)
    .unwrap();
    (path, dir, conn, Arc::new(reg))
}

fn with_run<R>(
    dir: &StateDir,
    reply: Result<(), ClientError>,
    run: impl FnOnce(&TicketRun<'_>) -> R,
) -> R {
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(eq(sid), eq("Your user answers: the nullable one"))
        .return_once(move |_, _| reply);
    let parts = RunParts {
        sessions,
        ..RunParts::new()
    };
    let ticket_run = parts.run(dir, None);
    run(&ticket_run)
}

#[test]
fn a_move_question_names_its_repo() {
    assert_eq!(
        Answer::move_target("Move to orders?"),
        Some("orders".into())
    );
    assert_eq!(Answer::move_target("Which repo?"), None);
}

#[test]
fn an_answer_the_session_did_not_get_leaves_the_question_open_and_keeps_no_hidden_copy() {
    let (path, dir, mut conn, reg) = world("unsent");
    let refused = with_run(&dir, Err(ClientError::NotRunning(SESSION.into())), |run| {
        Answer {
            key: KEY,
            text: "the nullable one",
        }
        .send_in(&reg, &Direct::on(&mut conn), run, None, 200)
        .unwrap_err()
        .to_string()
    });

    assert!(refused.contains("did not get your answer"), "{refused}");
    assert_eq!(
        Question::asked(&conn, KEY).as_deref(),
        Some("Which flag?"),
        "the question stays open"
    );
    assert!(
        !dir.ticket_work(&KEY.parse().unwrap())
            .join("answer.md")
            .exists(),
        "no hidden copy"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_answer_reaches_the_session_once_and_closes_the_question() {
    let (path, dir, mut conn, reg) = world("sent");
    let said = with_run(&dir, Ok(()), |run| {
        Answer {
            key: KEY,
            text: "the nullable one",
        }
        .send_in(&reg, &Direct::on(&mut conn), run, None, 200)
        .unwrap()
    });

    assert_eq!(said, format!("Sent to {SESSION}"));
    assert_eq!(Question::asked(&conn, KEY), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_answer_at_a_prompt_leaves_the_question_open_and_is_sent_after_the_prompt() {
    let (path, dir, mut conn, reg) = world("prompt");
    conn.write(|tx| tx.exec("UPDATE sessions SET state = 'waits_for_approval'", []))
        .unwrap();
    let answer = Answer {
        key: KEY,
        text: "the nullable one",
    };

    with_run(&dir, Ok(()), |run| {
        let refused = answer
            .send_in(&reg, &Direct::on(&mut conn), run, None, 200)
            .unwrap_err()
            .to_string();
        assert!(refused.contains("waits for your approval"), "{refused}");
        assert_eq!(Question::asked(&conn, KEY).as_deref(), Some("Which flag?"));
        conn.write(|tx| tx.exec("UPDATE sessions SET state = 'idle'", []))
            .unwrap();
        answer
            .send_in(&reg, &Direct::on(&mut conn), run, None, 300)
            .unwrap();
    });

    assert_eq!(Question::asked(&conn, KEY), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn sending_an_answer_unparks_a_parked_ticket() {
    let (path, dir, mut conn, reg) = world("unpark");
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

    with_run(&dir, Ok(()), |run| {
        Answer {
            key: KEY,
            text: "the nullable one",
        }
        .send_in(&reg, &Direct::on(&mut conn), run, None, 200)
        .unwrap();
    });

    assert!(!Ticket::of(&conn, KEY).is_parked());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
