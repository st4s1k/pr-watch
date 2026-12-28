use super::*;
use prw_store::{keep, store};
use std::sync::Arc;

fn button(step: &str, by_itself: bool) -> Value {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let row = json!({"key": "ABC-1", "mine": true, "category": "indeterminate"});
    Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        Some(step),
        &TicketPrs::default(),
        ButtonFlags {
            by_itself,
            ..ButtonFlags::default()
        },
    )
}

#[test]
fn a_ready_plan_offers_build_it_while_build_by_itself_is_off() {
    assert_eq!(
        button("plan_ready", false),
        json!({"label": "Build it", "act": "build", "primary": true})
    );
}

#[test]
fn a_ready_plan_offers_no_build_it_while_build_by_itself_is_on() {
    assert_eq!(button("plan_ready", true), Value::Null);
}

#[test]
fn only_a_ready_plan_offers_build_it() {
    for step in ["plan", "build", "pr"] {
        assert_eq!(button(step, false), Value::Null, "{step}");
    }
}

#[test]
fn a_claimed_ticket_offers_red_claim_and_an_own_task_has_no_button() {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let row = json!({"key": "ABC-1", "mine": true, "category": "indeterminate"});
    keep::Keep::on(&conn)
        .note_put(
            claimed::NOTE,
            "ABC-1",
            &json!({"by": "ORD-734-orders", "who": "session", "at": "2026-11-19T14:02:00Z"})
                .to_string(),
        )
        .unwrap();
    let offered = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        Some("not_yours"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(offered["label"], "Claim");
    assert_eq!(offered["act"], "unclaim");

    keep::Keep::on(&conn)
        .note_put(
            claimed::NOTE,
            "ABC-1",
            &json!({"by": "me", "who": "session", "own": "by hand", "at": "2026-11-19T14:02:00Z"})
                .to_string(),
        )
        .unwrap();
    let own = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        Some("not_yours"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(own, Value::Null);
}

#[test]
fn a_ticket_whose_claim_cannot_be_read_offers_claim() {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let row = json!({"key": "ABC-1", "mine": true, "category": "indeterminate"});
    keep::Keep::on(&conn)
        .note_put(claimed::NOTE, "ABC-1", "{")
        .unwrap();
    let offered = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        Some("not_yours"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(offered["label"], "Claim");
    assert_eq!(offered["act"], "unclaim");
}

#[test]
fn reopened_plan_offers_start_before_a_session_and_resume_when_its_session_ended() {
    use prw_core::session::Kind;
    use prw_store::door::Call;
    use prw_store::registry::Registry;

    let mut conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let row =
        json!({"key": "PRJ-4", "mine": true, "category": "indeterminate", "status": "In Progress"});
    crate::read::Read::keep(&mut conn, Arc::new(json!({"rows": [row]})));
    for (event, by, t) in [
        ("plan", "session:p", 100),
        ("written", "session:p", 110),
        ("build_it", "you", 120),
        ("test", "session:b", 130),
        ("pr_opened", "session:b", 140),
        ("merged", "check", 150),
        ("delivered", "session:b", 155),
        ("in_jira", "check", 160),
        ("reopened", "check", 900),
    ] {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-4",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, t)
        .unwrap();
    }
    crate::work::Work {
        repo: "orders".into(),
        folder: String::new(),
        branch: "PRJ-4-fix".into(),
    }
    .keep(&mut conn, "PRJ-4")
    .unwrap();

    let state_dir = StateDir::new("/nowhere");
    let btn = Button {
        conn: &conn,
        key: "PRJ-4",
    };
    let before = btn.of(
        &state_dir,
        &row,
        Some("plan"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(before["label"], "Start");

    let sid: prw_types::SessionId = "PRJ-4-orders-plan".parse().unwrap();
    let rec = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-4"),
        host: Some(sid.clone()),
        began: 1000,
        since: 1000,
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();

    let after = Button {
        conn: &conn,
        key: "PRJ-4",
    }
    .of(
        &state_dir,
        &row,
        Some("plan"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(after["label"], "Resume");
}

#[test]
fn parked_session_step_shows_why_in_stage_and_offers_resume_without_auto_resume() {
    use prw_store::door::ParkedLine;
    use prw_store::store::params;

    for (step, word) in [("plan", "Planning"), ("build", "Building")] {
        let mut conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
        let row = json!({
            "key": "PRJ-9",
            "mine": true,
            "category": "indeterminate",
            "status": "In Progress"
        });
        crate::read::Read::keep(&mut conn, Arc::new(json!({"rows": [row]})));
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, 1, 'app', '')",
                params![crate::flow::TABLE, "PRJ-9", step],
            )
        })
        .unwrap();
        ParkedLine {
            tbl: crate::flow::TABLE,
            key: "PRJ-9",
            line: "the watch closed a stuck session",
        }
        .park(&mut conn)
        .unwrap();

        let state_dir = StateDir::new("/nowhere");
        let prs = TicketPrs::default();
        assert_eq!(
            Ended {
                state_dir: &state_dir
            }
            .of(&conn, &prs, "PRJ-9"),
            None
        );
        let stage = crate::stage::Stage {
            conn: &conn,
            key: "PRJ-9",
            prs: &prs,
        }
        .of(&state_dir, None, None, false, None)
        .unwrap();
        assert_eq!(stage["parked"], true);
        assert_eq!(
            stage["text"],
            format!("{word} · parked: the watch closed a stuck session")
        );
        let offered = Button {
            conn: &conn,
            key: "PRJ-9",
        }
        .of(&state_dir, &row, Some(step), &prs, ButtonFlags::default());
        assert_eq!(
            offered,
            json!({"label": "Resume", "act": "start", "primary": false})
        );
    }
}
