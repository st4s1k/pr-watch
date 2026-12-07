use std::path::PathBuf;

use mockall::predicate::{eq, function};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_sessions::record::Record;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::*;
use crate::words::Words;

const KEY: &str = "PRJ-3001";
const SESSION: &str = "PRJ-3001-orders-plan";

fn asked(texts: &[&str]) -> Vec<One> {
    texts
        .iter()
        .map(|text| One {
            question: text.to_string(),
            ..One::default()
        })
        .collect()
}

fn world(name: &str, with_session: bool) -> (PathBuf, StateDir, Connection, Registry) {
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
    (path, dir, conn, reg)
}

#[test]
fn one_question_is_its_own_line_and_several_are_numbered() {
    assert_eq!(lines(&asked(&["Which?"])).unwrap().0, "Which?");
    assert_eq!(lines(&asked(&["A?", "B?"])).unwrap().0, "1. A? 2. B?");
    assert!(lines(&asked(&[])).is_err());
    assert!(lines(&asked(&["  "])).is_err());
}

#[test]
fn a_round_shows_as_questions_and_goes_to_the_session_as_one_message() {
    let (path, dir, mut conn, reg) = world("one-msg", true);
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| {
                text.contains("round of questions")
                    && text.contains("1. Which flag?")
                    && text.contains("Accepted your recommended answer: A nullable one")
                    && text.contains("2. Where is it stored?")
                    && text.contains("Their answer: In the orders table")
            }),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let shown = Round::shown(&conn, KEY).unwrap();
    assert_eq!(shown["left"], 2);
    assert_eq!(shown["acceptAll"], true);
    assert_eq!(shown["round"][0]["recommended"], "A nullable one");
    assert_eq!(shown["round"][0]["why"], "Orders may have none");
    assert_eq!(shown["round"][0]["text"], "Which flag?");
    assert_eq!(shown["round"][1]["recommended"], "");
    assert_eq!(shown["round"][1]["said"], "");

    for bad in [
        vec![json!({"n": 5, "accept": true})],
        vec![json!({"n": 1, "accept": true})],
        vec![json!({"n": 1, "text": "  "})],
    ] {
        assert!(
            Round::press(&reg, &mut conn, &run, KEY, &bad, 110).is_err(),
            "{bad:?}"
        );
    }
    assert_eq!(Round::shown(&conn, KEY).unwrap()["left"], 2);

    Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 0, "accept": true})],
        120,
    )
    .unwrap();
    let shown = Round::shown(&conn, KEY).unwrap();
    assert_eq!(shown["round"][0]["said"], "Accepted: A nullable one");
    assert_eq!(shown["left"], 1);
    assert_eq!(shown["acceptAll"], false);

    Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 0, "clear": true})],
        130,
    )
    .unwrap();
    assert_eq!(Round::shown(&conn, KEY).unwrap()["round"][0]["said"], "");

    Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 0, "accept": true})],
        140,
    )
    .unwrap();
    Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 1, "text": "In the orders table"})],
        150,
    )
    .unwrap();

    assert_eq!(Round::shown(&conn, KEY), None);
    assert_eq!(Question::asked(&conn, KEY), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_refused_send_keeps_the_last_answer_unkept_so_the_next_press_sends_again() {
    let (path, dir, mut conn, reg) = world("refused", false);
    let mut sessions = MockSessions::new();
    sessions.expect_send().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 0, "accept": true})],
        120,
    )
    .unwrap();
    assert_eq!(Round::shown(&conn, KEY).unwrap()["left"], 1);

    let first_err = Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 1, "text": "In the orders table"})],
        130,
    )
    .unwrap_err()
    .to_string();
    assert!(first_err.contains("no session"), "{first_err}");
    assert_eq!(Round::shown(&conn, KEY).unwrap()["left"], 1);

    let again_err = Round::press(
        &reg,
        &mut conn,
        &run,
        KEY,
        &[json!({"n": 1, "text": "In the orders table"})],
        140,
    )
    .unwrap_err()
    .to_string();
    assert!(again_err.contains("no session"), "{again_err}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
