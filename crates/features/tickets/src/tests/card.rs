use super::*;
use prw_core::session::Kind;
use prw_core::state::table_of;
use prw_core::table::Who;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::registry::Registry;

fn pr(merged: bool) -> Pr {
    Pr {
        repo: "storage".into(),
        number: prw_types::PrNumber::new(214),
        merged,
        closed: false,
        state_since: None,
    }
}

#[test]
fn a_done_ticket_has_no_stop_and_a_build_has() {
    assert!(!stoppable("done"), "Done has no Stop row");
    assert!(stoppable("build"));
    assert!(
        !stoppable("finishing"),
        "a merged ticket has nothing to stop"
    );
    assert!(!stoppable("moving_jira"));
}

#[test]
fn a_merged_step_counts_its_merge() {
    assert_eq!(merged_of(&[], Some(Step::MovingJira)), 1);
    assert_eq!(merged_of(&[], Some(Step::Build)), 0);
    assert_eq!(merged_of(&[pr(true), pr(true)], Some(Step::Done)), 2);
    assert_eq!(merged_of(&[pr(true), pr(false)], Some(Step::Pr)), 1);
    assert_eq!(
        merged_of(&[pr(false)], Some(Step::Over)),
        0,
        "a closed PR also leads to Over"
    );
}

fn term_of_card(ended: bool) -> Value {
    let path = std::env::temp_dir().join(format!("prw-card-term-{}-{ended}", std::process::id()));
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    Work {
        repo: "storage".into(),
        folder: "/work/storage".into(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-1")
    .unwrap();
    let sid: prw_types::SessionId = "PRJ-1-build".parse().unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    if ended {
        Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();
    }
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by) in [
        ("plan", "session:PRJ-1-build"),
        ("written", "session:PRJ-1-build"),
        ("build_it", "you"),
    ] {
        let call = Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-1",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, 1_000_000).unwrap();
    }
    let subtasks: Vec<String> = Vec::new();
    let family = Family::new("PRJ-1", &subtasks);
    let card = Card {
        state_dir: &dir,
        family: &family,
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    drop(conn);
    drop(std::fs::remove_dir_all(path));
    card
}

#[test]
fn a_started_card_names_its_running_session() {
    assert_eq!(
        term_of_card(false)["term"],
        json!({"id": "PRJ-1-build", "name": "PRJ-1: PR Watch's session on it"})
    );
    assert_eq!(term_of_card(true)["term"], Value::Null);
}

#[test]
fn a_build_with_no_live_session_offers_stop() {
    let card = term_of_card(true);
    assert_eq!(card["term"], Value::Null);
    assert_eq!(card["stop"], true, "the step can stop, a session or none");
}

#[test]
fn card_sends_criteria_repo_why_and_question_as_pieces() {
    let path = std::env::temp_dir().join(format!("prw-card-pieces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    Work {
        repo: "storage".into(),
        folder: "/work/storage".into(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-2")
    .unwrap();
    let plan_dir = dir.ticket_work(&"PRJ-2".parse().unwrap());
    std::fs::create_dir_all(&plan_dir).unwrap();
    std::fs::write(
        plan_dir.join("plan.md"),
        "Repo: storage\nWhy this repo: owns `ce_type` handler\n\n- [planned] A event with ce_type `a-b.v1` adds it\n",
    )
    .unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    reg.add(table_of::<Question>());
    let question_text = "Should `ce_type` use `a-b.v1`?";
    Question::advance(
        &reg,
        &mut conn,
        "PRJ-2",
        crate::question::QuestionEvent::Ask,
        Who::Session("PRJ-2-plan"),
        1_000_000,
    )
    .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put(Question::ASKED, "PRJ-2", question_text)
        .unwrap();
    Round::keep(
        &mut conn,
        "PRJ-2",
        question_text,
        &[json!({"question": "Use `a-b.v1` here?", "recommended": "Yes", "why": "Matches schema"})],
    )
    .unwrap();
    let subtasks: Vec<String> = Vec::new();
    let family = Family::new("PRJ-2", &subtasks);
    let card = Card {
        state_dir: &dir,
        family: &family,
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    assert_eq!(
        card["criteria"][0]["pieces"],
        json!([
            {"kind": "text", "text": "A event with ce_type "},
            {"kind": "code", "text": "a-b.v1"},
            {"kind": "text", "text": " adds it"},
        ])
    );
    assert_eq!(
        card["repo"]["whyPieces"],
        json!([
            {"kind": "text", "text": "owns "},
            {"kind": "code", "text": "ce_type"},
            {"kind": "text", "text": " handler"},
        ])
    );
    assert_eq!(
        card["questions"][0]["pieces"],
        json!([
            {"kind": "text", "text": "Should "},
            {"kind": "code", "text": "ce_type"},
            {"kind": "text", "text": " use "},
            {"kind": "code", "text": "a-b.v1"},
            {"kind": "text", "text": "?"},
        ])
    );
    assert_eq!(
        card["questions"][0]["round"][0]["pieces"],
        json!([
            {"kind": "text", "text": "Use "},
            {"kind": "code", "text": "a-b.v1"},
            {"kind": "text", "text": " here?"},
        ])
    );
}

#[test]
fn subtask_question_carries_parent_story_chat_key_and_standalone_uses_own_key() {
    let path = std::env::temp_dir().join(format!("prw-card-chat-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    for key in ["API-10", "API-11", "API-12"] {
        Work {
            repo: "storage".into(),
            folder: "/work/storage".into(),
            branch: String::new(),
        }
        .keep(&mut conn, key)
        .unwrap();
    }
    prw_store::claimed::Claims(&conn)
        .keep_read(std::sync::Arc::new(json!({
            "rows": [
                {"key": "API-10", "subtask": false},
                {"key": "API-11", "subtask": true, "parent": {"key": "API-10"}},
                {"key": "API-12", "subtask": false},
            ]
        })))
        .unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    reg.add(table_of::<Question>());
    for key in ["API-11", "API-12"] {
        Question::advance(
            &reg,
            &mut conn,
            key,
            crate::question::QuestionEvent::Ask,
            Who::Session("session-1"),
            1_000_000,
        )
        .unwrap();
        prw_store::keep::Keep::on(&conn)
            .note_put(Question::ASKED, key, "Which path?")
            .unwrap();
    }
    let subtasks = vec!["API-11".to_string()];
    let story_family = Family::new("API-10", &subtasks);
    let story_card = Card {
        state_dir: &dir,
        family: &story_family,
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    let empty: Vec<String> = Vec::new();
    let subtask_family = Family::new("API-11", &empty);
    let subtask_card = Card {
        state_dir: &dir,
        family: &subtask_family,
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    let standalone_family = Family::new("API-12", &empty);
    let standalone_card = Card {
        state_dir: &dir,
        family: &standalone_family,
        prs: &TicketPrs::default(),
    }
    .of(&conn, None, None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    assert_eq!(story_card["questions"][0]["key"], "API-11");
    assert_eq!(story_card["questions"][0]["chat_key"], "API-10");
    assert_eq!(subtask_card["questions"][0]["key"], "API-11");
    assert_eq!(subtask_card["questions"][0]["chat_key"], "API-10");
    assert_eq!(standalone_card["questions"][0]["key"], "API-12");
    assert_eq!(standalone_card["questions"][0]["chat_key"], "API-12");
}
