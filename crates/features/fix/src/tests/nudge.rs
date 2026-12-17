use super::*;
use prw_core::sessions::MockSessions;
use prw_sessions::record::Line;
use prw_store::store;

#[test]
fn a_session_waiting_on_a_person_is_not_nudged() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-nudge-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&*dir);
    std::fs::create_dir_all(&*dir).unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let id: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = Record {
        line: Line {
            waits: "the pod names".into(),
            on: "the user".into(),
            ..Default::default()
        },
        ..Record::new(id.clone())
    };
    let note = format!("{id}/orders#167");
    keep::Keep::on(&conn).note_put(TOLD_AT, &note, "0").unwrap();
    keep::Keep::on(&conn).note_put(TOLD, &note, "c1").unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_send().never();

    Nudge::run(
        &mut conn,
        &dir,
        &sessions,
        3600,
        "orders#167",
        &session,
        "c1",
    )
    .unwrap();
}

#[test]
fn a_session_at_a_prompt_is_not_nudged_and_is_reminded_once_after_the_prompt() {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-nudge-prompt-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&*dir);
    std::fs::create_dir_all(&*dir).unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let id: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = Record {
        host: Some(id.clone()),
        state: "waits_for_approval".into(),
        event: "approval".into(),
        ..Record::new(id.clone())
    };
    Record::claim(&mut conn, &session, false).unwrap();
    Record::set_state(&mut conn, &id, prw_sessions::Session::WaitsForApproval).unwrap();
    let note = format!("{id}/orders#167");
    keep::Keep::on(&conn).note_put(TOLD_AT, &note, "0").unwrap();
    keep::Keep::on(&conn).note_put(TOLD, &note, "c1").unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_send().times(1).returning(|_, _| Ok(()));
    let nudged = |conn: &mut Db| {
        Nudge::run(conn, &dir, &sessions, 3600, "orders#167", &session, "c1").unwrap();
        keep::Keep::on(conn)
            .note_get(NUDGED, "orders#167/c1")
            .unwrap()
            .is_some()
    };

    assert!(!nudged(&mut conn));
    Record::set_state(&mut conn, &id, prw_sessions::Session::Idle).unwrap();
    assert!(nudged(&mut conn));
}
