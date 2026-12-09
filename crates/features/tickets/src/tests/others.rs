use super::*;
use crate::question::NewQuestion;
use mockall::predicate::{eq, function};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_sessions::record::Record;
use prw_store::store;
use prw_types::statedir::StateDir;

fn conn() -> Connection {
    store::open(std::path::Path::new(":memory:")).expect("an in-memory db")
}

#[test]
fn a_decision_with_no_link_is_kept_and_the_storys_next_review_reads_it_as_the_newest() {
    let mut conn = conn();
    let story = Others { key: "PRJ-2121" };
    story
        .decision(
            &mut conn,
            "Flags default to false",
            "https://docs.example.test/d1",
            100,
        )
        .expect("a decision with its link");
    story
        .decision(&mut conn, "Ship it behind the flag", "", 200)
        .expect("a decision made in the chat needs no link");
    let shown = story.shown(&conn);
    assert_eq!(shown[0]["text"], "Ship it behind the flag", "{shown:?}");
    assert_eq!(shown.len(), 2);
}

#[test]
fn a_note_leaves_waits_for_a_decision_and_stays_listed_until_you_settle_it() {
    let mut conn = conn();
    let parts = json!({"title": "Two columns are there already"});
    let id = Question::add(
        &mut conn,
        "PRJ-2121",
        &NewQuestion {
            role: "architect",
            blocks: "the build",
            parts: &parts,
            pr: None,
            decision: None,
            note: true,
        },
        100,
    )
    .unwrap();
    let listed = Others::questions(&conn, &["PRJ-2121"]);
    assert_eq!(
        (&listed[0]["kind"], &listed[0]["blocks"]),
        (&json!("note"), &json!("")),
        "a note blocks nothing"
    );
    assert!(Others::waits(&conn, "PRJ-2121", Some(&id)));
    let mut all = Question::all(&conn, "PRJ-2121");
    all[0]["decided"] = json!("2026-12-01T10:00:00Z");
    Question::keep_all(&mut conn, "PRJ-2121", &all).unwrap();
    assert_eq!(Others::questions(&conn, &["PRJ-2121"]), Vec::<Value>::new());
    assert!(!Others::waits(&conn, "PRJ-2121", Some(&id)));
}

#[test]
fn an_answer_to_a_question_for_others_goes_to_the_session_and_becomes_a_decision() {
    const LINK: &str = "https://chat.example.test/thread/42";
    let path = std::env::temp_dir().join(format!("prw-others-ans-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let sid: prw_types::SessionId = "PRJ-2121-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-2121"),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let parts = json!({"title": "Nullable flag", "parts": ["Is the flag nullable?"]});
    let id = Question::add(
        &mut conn,
        "PRJ-2121",
        &NewQuestion {
            role: "ann",
            blocks: "none",
            parts: &parts,
            pr: None,
            decision: None,
            note: false,
        },
        100,
    )
    .unwrap();
    assert_eq!(id, "q1");

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-2121-orders-plan".parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| {
                text.contains("No, it is not nullable")
                    && text.contains(LINK)
                    && text.contains("ticket-workflow decided PRJ-2121 q1")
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
    let others = Others { key: "PRJ-2121" };

    for (qid, text, link) in [
        ("q1", "No, it is not", "not a link"),
        ("q1", "  ", LINK),
        ("q9", "No", LINK),
    ] {
        assert!(others
            .answer(&mut conn, &run, qid, text, link, 200)
            .is_err());
    }

    let sent = others
        .answer(&mut conn, &run, "q1", "No, it is not nullable", LINK, 200)
        .unwrap();
    assert_eq!(sent, "Sent to PRJ-2121-orders-plan");
    let listed = Others::questions(&conn, &["PRJ-2121"]);
    assert_eq!(listed[0]["answer"]["text"], "No, it is not nullable");
    let decided = others.shown(&conn);
    assert_eq!(decided[0]["link"], LINK);
    assert_eq!(decided[0]["question"], "PRJ-2121/q1");

    others
        .decision(&mut conn, "Ship it behind the flag", LINK, 300)
        .unwrap();
    let decided = others.shown(&conn);
    assert_eq!(decided[0]["text"], "Ship it behind the flag");
    assert_eq!(decided.len(), 2);
    assert!(others.decision(&mut conn, "x", "no", 400).is_err());

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
