use super::*;
use crate::question::NewQuestion;
use crate::runparts::RunParts;
use mockall::predicate::{eq, function};
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_pr::engine::QUESTIONS;
use prw_sessions::record::Record;
use prw_store::store;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use std::sync::Arc;

fn conn() -> Db {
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
    Question::change_one(&conn, "PRJ-2121", &id, |one| {
        one["decided"] = json!("2026-12-01T10:00:00Z");
    })
    .unwrap();
    assert_eq!(Others::questions(&conn, &["PRJ-2121"]), Vec::<Value>::new());
    assert!(!Others::waits(&conn, "PRJ-2121", Some(&id)));
}

#[test]
fn an_answer_to_a_question_for_others_goes_to_the_session_and_becomes_a_decision() {
    const LINK: &str = "https://chat.example.test/thread/42";
    let path = fresh_dir("prw-others-ans");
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
    let parts = RunParts {
        sessions,
        ..RunParts::new()
    };
    let run = parts.run(&dir, None);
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

#[test]
fn close_done_stamps_closed_tickets_and_skips_indeterminate_or_fixing() {
    let path = fresh_dir("prw-others-close-done");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();

    let parts = json!({"title": "A note"});
    for key in ["PRJ-401", "PRJ-402", "PRJ-403", "PRJ-404"] {
        Question::add(
            &mut conn,
            key,
            &NewQuestion {
                role: "architect",
                blocks: "none",
                parts: &parts,
                pr: None,
                decision: None,
                note: true,
            },
            100,
        )
        .unwrap();
    }

    let live_id: prw_types::SessionId = "PRJ-403-orders-build".parse().unwrap();
    let live = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-403"),
        host: Some(live_id.clone()),
        ..Record::new(live_id)
    };
    Record::claim(&mut conn, &live, false).unwrap();

    let mut reg = prw_store::registry::Registry::default();
    reg.add(prw_core::state::table_of::<Step>());
    for (event, by) in [
        ("plan", "session:PRJ-404-build"),
        ("written", "session:PRJ-404-build"),
        ("build_it", "you"),
    ] {
        let call = prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-404",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, 100).unwrap();
    }
    prw_store::keep::Keep::on(&conn)
        .note_put(
            "ticket-work",
            "PRJ-404",
            &json!({"repo": "orders", "folder": "/tmp/f", "branch": "PRJ-404-fix"}).to_string(),
        )
        .unwrap();

    let data = json!({
        "rows": [
            {"key": "PRJ-401", "category": "done"},
            {"key": "PRJ-402", "category": "indeterminate"},
            {"key": "PRJ-403", "category": "done"},
            {"key": "PRJ-404", "category": "done"}
        ]
    });

    prw_types::loads::Loads::reset();
    Others::close_done(&dir, &mut conn, &data);
    assert_eq!(
        prw_types::loads::Loads::count(prw_types::loads::Load::Live),
        1
    );
    Others::close_done(&dir, &mut conn, &data);

    let closed = Question::all(&conn, "PRJ-401");
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0]["decided"], json!("Ticket closed in Jira"));
    assert_eq!(closed[0]["parts"]["title"], json!("A note"));
    assert_eq!(Others::questions(&conn, &["PRJ-401"]), Vec::<Value>::new());

    assert_eq!(Others::questions(&conn, &["PRJ-402"]).len(), 1);
    assert_eq!(Others::questions(&conn, &["PRJ-403"]).len(), 1);
    assert_eq!(Others::questions(&conn, &["PRJ-404"]).len(), 1);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn dismiss_stamps_decided_and_keeps_record() {
    let mut conn = conn();
    let parts = json!({"title": "Note to dismiss"});
    let id = Question::add(
        &mut conn,
        "PRJ-2122",
        &NewQuestion {
            role: "architect",
            blocks: "none",
            parts: &parts,
            pr: None,
            decision: None,
            note: true,
        },
        100,
    )
    .unwrap();

    assert!(Others::dismiss(&mut conn, "PRJ-2122", "q99").is_err());
    assert_eq!(
        Others::dismiss(&mut conn, "PRJ-2122", &id).unwrap(),
        format!("PRJ-2122/{id}: dismissed")
    );
    assert_eq!(
        Others::dismiss(&mut conn, "PRJ-2122", &id).unwrap(),
        format!("PRJ-2122/{id}: dismissed")
    );
    let kept = Question::all(&conn, "PRJ-2122");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["decided"], json!("Dismissed"));
    assert_eq!(kept[0]["parts"]["title"], json!("Note to dismiss"));
    assert_eq!(Others::questions(&conn, &["PRJ-2122"]), Vec::<Value>::new());
    assert!(!Others::waits(&conn, "PRJ-2122", Some(&id)));
}

#[test]
fn answer_settles_non_blocking_or_done_without_waking_ended_session() {
    let path = fresh_dir("prw-others-settle");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();

    let ended_id: prw_types::SessionId = "PRJ-301-orders-build".parse().unwrap();
    let ended = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-301"),
        host: Some(ended_id.clone()),
        state: "ended".into(),
        ..Record::new(ended_id)
    };
    Record::claim(&mut conn, &ended, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = ?1",
            ["PRJ-301-orders-build"],
        )
    })
    .unwrap();

    let parts = json!({"title": "Note on build"});
    let note_id = Question::add(
        &mut conn,
        "PRJ-301",
        &NewQuestion {
            role: "architect",
            blocks: "none",
            parts: &parts,
            pr: None,
            decision: None,
            note: true,
        },
        100,
    )
    .unwrap();
    let non_block_id = Question::add(
        &mut conn,
        "PRJ-301",
        &NewQuestion {
            role: "lead",
            blocks: "none",
            parts: &parts,
            pr: None,
            decision: None,
            note: false,
        },
        101,
    )
    .unwrap();
    let blocking_id = Question::add(
        &mut conn,
        "PRJ-301",
        &NewQuestion {
            role: "lead",
            blocks: "the build",
            parts: &parts,
            pr: None,
            decision: None,
            note: false,
        },
        102,
    )
    .unwrap();

    let done_id: prw_types::SessionId = "PRJ-302-orders-build".parse().unwrap();
    let done_session = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-302"),
        host: Some(done_id.clone()),
        state: "ended".into(),
        ..Record::new(done_id)
    };
    Record::claim(&mut conn, &done_session, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = ?1",
            ["PRJ-302-orders-build"],
        )
    })
    .unwrap();
    Read::keep(
        &mut conn,
        Arc::new(json!({"rows": [
            {"key": "PRJ-301", "category": "indeterminate"},
            {"key": "PRJ-302", "category": "done"}
        ]})),
    );
    let done_q = Question::add(
        &mut conn,
        "PRJ-302",
        &NewQuestion {
            role: "lead",
            blocks: "the build",
            parts: &parts,
            pr: None,
            decision: None,
            note: false,
        },
        103,
    )
    .unwrap();

    let sessionless_q = Question::add(
        &mut conn,
        "PRJ-303",
        &NewQuestion {
            role: "lead",
            blocks: "the build",
            parts: &parts,
            pr: None,
            decision: None,
            note: false,
        },
        104,
    )
    .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_send().times(0);
    let wake_id: prw_types::SessionId = "PRJ-301-orders-build".parse().unwrap();
    sessions
        .expect_info()
        .with(eq(wake_id))
        .returning(|_| Ok(json!({})));
    let parts = RunParts {
        sessions,
        ..RunParts::new()
    };
    let run = parts.run(&dir, None);

    let open = Others { key: "PRJ-301" };
    assert_eq!(
        open.answer(&mut conn, &run, &note_id, "Noted", "", 200)
            .unwrap(),
        format!("PRJ-301/{note_id}: decided")
    );
    assert_eq!(
        open.answer(&mut conn, &run, &non_block_id, "Keep it", "", 201)
            .unwrap(),
        format!("PRJ-301/{non_block_id}: decided")
    );
    let kept = Question::all(&conn, "PRJ-301");
    assert_eq!(kept[0]["answer"]["text"], "Noted");
    assert_eq!(kept[0]["decided"], "Noted");
    assert_eq!(kept[1]["decided"], "Keep it");
    assert!(open.shown(&conn).iter().any(|d| d["text"] == "Noted"));

    let blocking_res = open.answer(&mut conn, &run, &blocking_id, "Use v2", "", 202);
    assert!(
        blocking_res.is_err(),
        "open blocking question with ended session still tries run.tell"
    );

    let done = Others { key: "PRJ-302" };
    assert_eq!(
        done.answer(&mut conn, &run, &done_q, "Closed anyway", "", 203)
            .unwrap(),
        format!("PRJ-302/{done_q}: decided")
    );
    assert_eq!(Others::questions(&conn, &["PRJ-302"]), Vec::<Value>::new());

    let sessionless = Others { key: "PRJ-303" };
    assert_eq!(
        sessionless
            .answer(&mut conn, &run, &sessionless_q, "Decided", "", 204)
            .unwrap(),
        format!("PRJ-303/{sessionless_q}: decided")
    );
    assert_eq!(Others::questions(&conn, &["PRJ-303"]), Vec::<Value>::new());

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_failed_sessions_read_closes_no_question() {
    let path = fresh_dir("prw-others-sessions-unread");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    Question::add(
        &mut conn,
        "PRJ-403",
        &NewQuestion {
            role: "architect",
            blocks: "none",
            parts: &json!({"title": "A note"}),
            pr: None,
            decision: None,
            note: true,
        },
        100,
    )
    .unwrap();
    let live_id: prw_types::SessionId = "PRJ-403-orders-build".parse().unwrap();
    let live = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-403"),
        host: Some(live_id.clone()),
        ..Record::new(live_id)
    };
    Record::claim(&mut conn, &live, false).unwrap();
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let data = json!({"rows": [{"key": "PRJ-403", "category": "done"}]});
    let ((), logged) = prw_core::log::captured(|| Others::close_done(&dir, &mut conn, &data));

    assert_eq!(Others::questions(&conn, &["PRJ-403"]).len(), 1);
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(logged[0].contains("no such table"), "{logged:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_unreadable_list_is_left_by_the_close_of_a_done_ticket_and_still_waits() {
    let path = fresh_dir("prw-others-list-unread");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let damaged = r#"[{"id":"q1","#;
    let notes = |conn: &Db, key: &str| {
        prw_store::keep::Keep::on(conn)
            .note_get(QUESTIONS, key)
            .unwrap()
    };
    for (key, text) in [("PRJ-405", damaged), ("PRJ-406", r#"[{"id":"q1"}]"#)] {
        prw_store::keep::Keep::on(&conn)
            .note_put(QUESTIONS, key, text)
            .unwrap();
    }

    let data = json!({"rows": [
        {"key": "PRJ-405", "category": "done"},
        {"key": "PRJ-406", "category": "done"},
    ]});
    let ((), logged) = prw_core::log::captured(|| Others::close_done(&dir, &mut conn, &data));

    assert_eq!(notes(&conn, "PRJ-405").as_deref(), Some(damaged));
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(logged[0].contains("PRJ-405's questions"), "{logged:?}");
    assert!(Others::waits(&conn, "PRJ-405", Some("q1")));
    assert!(Question::open_for_others(&conn, "PRJ-405"));
    assert!(!Others::waits(&conn, "PRJ-406", Some("q1")), "closed");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_answer_waits_while_the_session_that_needs_it_cannot_be_read() {
    let path = fresh_dir("prw-others-damaged");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let question = Question::add(
        &mut conn,
        "PRJ-404",
        &NewQuestion {
            role: "lead",
            blocks: "the build",
            parts: &json!({"title": "Nullable flag"}),
            pr: None,
            decision: None,
            note: false,
        },
        100,
    )
    .unwrap();
    let id: prw_types::SessionId = "PRJ-404-orders-build".parse().unwrap();
    let ended = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-404"),
        host: Some(id.clone()),
        ..Record::new(id.clone())
    };
    Record::claim(&mut conn, &ended, false).unwrap();
    Record::set_state(&mut conn, &id, prw_sessions::Session::Ended).unwrap();
    crate::runparts::damage_session(&conn, id.as_str());

    let parts = RunParts::new();
    let answered = Others { key: "PRJ-404" }.answer(
        &mut conn,
        &parts.run(&dir, None),
        &question,
        "Yes",
        "",
        200,
    );

    assert!(
        matches!(answered, Err(Error::SessionsUnread(_))),
        "{answered:?}"
    );
    let open = Others::questions(&conn, &["PRJ-404"]);
    assert!(open[0]["answer"].is_null(), "{open:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_question_of_a_fix_with_an_open_pr_stays_open_while_the_pull_requests_cannot_be_read() {
    let path = fresh_dir("prw-others-prs-unread");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);
    let question = NewQuestion {
        role: "architect",
        blocks: "none",
        parts: &json!({"title": "A note"}),
        pr: None,
        decision: None,
        note: true,
    };
    Question::add(&mut conn, "PRJ-404", &question, 100).unwrap();
    prw_store::door::Call {
        tbl: crate::flow::TABLE,
        key: "PRJ-404",
        event: "plan",
        by: "session:PRJ-404-plan",
        version: None,
        why: Some("plan"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 100)
    .unwrap();
    crate::work::Work {
        repo: "orders".into(),
        folder: String::new(),
        branch: "PRJ-404-fix".into(),
    }
    .keep(&mut conn, "PRJ-404")
    .unwrap();
    let picture = prw_pr::picture::Picture {
        mine: true,
        ticket: "PRJ-404".parse().ok(),
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "orders#404",
            100,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    let data = json!({"rows": [{"key": "PRJ-404", "category": "done"}]});

    prw_store::testhelp::TestDb::rename_table(&dir.db(), "pictures", "pictures_gone").unwrap();
    let ((), logged) = prw_core::log::captured(|| Others::close_done(&dir, &mut conn, &data));

    assert_eq!(Others::questions(&conn, &["PRJ-404"]).len(), 1);
    assert_eq!(
        logged,
        ["closing the questions of done tickets waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
