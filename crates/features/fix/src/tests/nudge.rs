use super::*;
use prw_core::sessions::MockSessions;
use prw_store::store;

#[test]
fn nudge_shell_skips_prompt_and_reminds_once_when_idle() {
    let dir =
        StateDir::new(std::env::temp_dir().join(format!("prw-nudge-shell-{}", std::process::id())));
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
    assert!(keep::Keep::on(&conn)
        .note_get(NUDGED, "orders#167/c1")
        .unwrap()
        .is_none());
    Record::set_state(&mut conn, &id, prw_sessions::Session::Idle).unwrap();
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
    assert!(keep::Keep::on(&conn)
        .note_get(NUDGED, "orders#167/c1")
        .unwrap()
        .is_some());
}
