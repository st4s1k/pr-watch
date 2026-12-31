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
fn a_claimed_ticket_offers_red_claim_and_an_own_task_offers_restart_until_merged() {
    use prw_core::session::Kind;
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;

    let mut conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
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
    let restart = json!({"label": "Restart", "act": "start", "primary": true});
    let own_nothing = Button {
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
    assert_eq!(own_nothing, restart);

    let open_pic = Picture {
        mine: true,
        ticket: "ABC-1".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#12",
            100,
            &serde_json::to_string(&open_pic).unwrap(),
        )
        .unwrap();
    let open_prs = TicketPrs::read(&conn);
    let own_open = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        Some("not_yours"),
        &open_prs,
        ButtonFlags::default(),
    );
    assert_eq!(own_open, restart);

    let sid: prw_types::SessionId = "ABC-1-orders-plan".parse().unwrap();
    let rec = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("ABC-1"),
        host: Some(sid.clone()),
        began: 100,
        since: 100,
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    let own_live = Button {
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
    assert_eq!(own_live, Value::Null);

    Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();
    let own_after_ended = Button {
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
    assert_eq!(own_after_ended, restart);

    let merged_pic = Picture {
        mine: true,
        ticket: "ABC-1".parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#12",
            200,
            &serde_json::to_string(&merged_pic).unwrap(),
        )
        .unwrap();
    let merged_prs = TicketPrs::read(&conn);
    let own_merged = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        Some("not_yours"),
        &merged_prs,
        ButtonFlags::default(),
    );
    assert_eq!(own_merged, Value::Null);
}

#[test]
fn stale_done_without_pr_offers_restart_including_subtasks() {
    use prw_core::session::Kind;
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;

    let mut conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let open_row = json!({"key": "ABC-2", "mine": true, "category": "indeterminate"});
    let done_row = json!({"key": "ABC-2", "mine": true, "category": "done"});
    let restart = json!({"label": "Restart", "act": "start", "primary": true});

    let lone = Button {
        conn: &conn,
        key: "ABC-2",
    }
    .of(
        &StateDir::new("/nowhere"),
        &open_row,
        Some("done"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(lone, restart);

    let nested = Button {
        conn: &conn,
        key: "ABC-2",
    }
    .of(
        &StateDir::new("/nowhere"),
        &open_row,
        Some("done"),
        &TicketPrs::default(),
        ButtonFlags {
            nested: true,
            ..ButtonFlags::default()
        },
    );
    assert_eq!(nested, restart);

    let on_done_jira = Button {
        conn: &conn,
        key: "ABC-2",
    }
    .of(
        &StateDir::new("/nowhere"),
        &done_row,
        Some("done"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(on_done_jira, Value::Null);

    let sid: prw_types::SessionId = "ABC-2-orders-plan".parse().unwrap();
    let rec = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("ABC-2"),
        host: Some(sid.clone()),
        began: 100,
        since: 100,
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    let with_live = Button {
        conn: &conn,
        key: "ABC-2",
    }
    .of(
        &StateDir::new("/nowhere"),
        &open_row,
        Some("done"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(with_live, Value::Null);

    Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();
    let with_ended = Button {
        conn: &conn,
        key: "ABC-2",
    }
    .of(
        &StateDir::new("/nowhere"),
        &open_row,
        Some("done"),
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(with_ended, restart);

    let merged_pic = Picture {
        mine: true,
        ticket: "ABC-2".parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#99",
            200,
            &serde_json::to_string(&merged_pic).unwrap(),
        )
        .unwrap();
    let merged_prs = TicketPrs::read(&conn);
    let with_merged_pr = Button {
        conn: &conn,
        key: "ABC-2",
    }
    .of(
        &StateDir::new("/nowhere"),
        &open_row,
        Some("done"),
        &merged_prs,
        ButtonFlags::default(),
    );
    assert_eq!(with_merged_pr, Value::Null);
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
            json!({"label": "Resume", "act": "start", "primary": true})
        );
    }
}

#[test]
fn nested_subtask_resolve_covers_ready_stale_blocked_dependency_and_active_sibling() {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let state_dir = StateDir::new("/nowhere");
    let prs = TicketPrs::default();
    let btn = Button {
        conn: &conn,
        key: "SUB-2",
    };

    let open_row = json!({
        "key": "SUB-2",
        "mine": true,
        "subtask": true,
        "status": "To Do",
        "category": "new"
    });
    let ready = btn.resolve(
        &state_dir,
        &open_row,
        None,
        &prs,
        ButtonFlags {
            nested: true,
            ..ButtonFlags::default()
        },
    );
    assert_eq!(
        ready.button,
        json!({"label": "Start", "act": "start", "primary": false, "title": "Starts SUB-2 alone"})
    );
    assert_eq!(ready.start_held, None);

    for stale in [
        json!({"key": "SUB-2", "mine": true, "subtask": true, "status": "Blocked", "category": "indeterminate"}),
        json!({"key": "SUB-2", "mine": true, "subtask": true, "status": "To Do", "category": "new", "flagged": true}),
    ] {
        let offer = btn.resolve(
            &state_dir,
            &stale,
            None,
            &prs,
            ButtonFlags {
                nested: true,
                ..ButtonFlags::default()
            },
        );
        assert_eq!(
            offer.button,
            json!({"label": "Start", "act": "start", "primary": false, "title": BLOCKED_START_HOVER})
        );
        assert_eq!(offer.start_held, None);
    }

    let blocked = btn.resolve(
        &state_dir,
        &open_row,
        None,
        &prs,
        ButtonFlags {
            nested: true,
            open_dependency: Some("PRJ-99"),
            active_sibling: Some("SUB-1"),
            ..ButtonFlags::default()
        },
    );
    assert_eq!(blocked.button, Value::Null);
    assert_eq!(blocked.start_held.as_deref(), Some("Blocked by PRJ-99"));

    let sibling_busy = btn.resolve(
        &state_dir,
        &open_row,
        None,
        &prs,
        ButtonFlags {
            nested: true,
            active_sibling: Some("SUB-1"),
            ..ButtonFlags::default()
        },
    );
    assert_eq!(sibling_busy.button, Value::Null);
    assert_eq!(
        sibling_busy.start_held.as_deref(),
        Some("SUB-1 is building")
    );

    let lone = btn.resolve(&state_dir, &open_row, None, &prs, ButtonFlags::default());
    assert_eq!(
        lone.button,
        json!({"label": "Start", "act": "start", "primary": true})
    );
    assert_eq!(lone.start_held, None);
}

fn told_unblocked(conn: &Db, key: &str) {
    use crate::rules::unblock::{BlockerLink, Seen, UnblockRow, Unblocks};
    let rows = [UnblockRow {
        key,
        parent: None,
        done: false,
        held: true,
        links: vec![BlockerLink {
            key: "ABC-9",
            cleared: true,
            pr_merged: false,
        }],
    }];
    let step = Unblocks { rows: &rows }.step(&Seen::default());
    crate::unblocking::Unblocking::keep(conn, &step.seen);
}

#[test]
fn a_held_ticket_whose_blockers_cleared_offers_unblock() {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    told_unblocked(&conn, "ABC-1");
    let row = json!({"key": "ABC-1", "mine": true, "category": "new", "status": "Blocked"});
    let offered = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        None,
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_eq!(offered["act"], "unblock");
    assert_eq!(offered["label"], "Unblock");
}

#[test]
fn a_held_ticket_not_told_unblocked_offers_no_unblock() {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let row = json!({"key": "ABC-1", "mine": true, "category": "new", "status": "Blocked"});
    let offered = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(
        &StateDir::new("/nowhere"),
        &row,
        None,
        &TicketPrs::default(),
        ButtonFlags::default(),
    );
    assert_ne!(offered["act"], "unblock");
}
