use super::*;
use crate::tell::{TOLD, TOLD_AT};
use prw_core::sessions::MockSessions;
use prw_store::store;
use prw_store::testhelp::TestDb;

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

#[test]
fn a_stop_that_cannot_be_read_sends_no_reminder() {
    let dir = StateDir::new(prw_types::fresh_dir("prw-nudge-stop-unread"));
    let mut conn = store::open(&dir.db()).unwrap();
    let id: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = Record {
        host: Some(id.clone()),
        state: "idle".into(),
        ..Record::new(id.clone())
    };
    let note = format!("{id}/orders#167");
    keep::Keep::on(&conn).note_put(TOLD_AT, &note, "0").unwrap();
    keep::Keep::on(&conn).note_put(TOLD, &note, "c1").unwrap();
    Tell::of(id.as_str(), "orders#167").stop(&mut conn).unwrap();
    TestDb::hide_note(&conn, "tellstopped", "orders#167").unwrap();
    let mut mocks = crate::world::Mocks::default();
    mocks.sessions.expect_send().never();

    let reminded = Nudge::run(
        &mut conn,
        &dir,
        &mocks.sessions,
        3600,
        "orders#167",
        &session,
        "c1",
    );

    assert!(reminded.is_err());
    let nudged = keep::Keep::on(&conn).note_get(NUDGED, "orders#167/c1");
    assert_eq!(nudged.unwrap(), None);
}

#[test]
fn findings_told_at_different_times_are_reminded_each_on_its_own_clock() {
    let dir = StateDir::new(prw_types::fresh_dir("prw-nudge-two-clocks"));
    let mut conn = store::open(&dir.db()).unwrap();
    let id: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = Record {
        host: Some(id.clone()),
        state: "idle".into(),
        ..Record::new(id.clone())
    };
    Record::claim(&mut conn, &session, false).unwrap();
    let t1 = 1_700_000_000;
    let t2 = t1 + 15 * 60;
    let tell = Tell::of(id.as_str(), "orders#167");
    tell.heard(&mut conn, "f1", t1).unwrap();
    tell.also_heard(&mut conn, "f2", t2).unwrap();

    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log = std::sync::Arc::clone(&sent);
    let mut mocks = crate::world::Mocks::default();
    mocks.sessions.expect_send().returning(move |_, text| {
        log.lock().unwrap().push(text.to_string());
        Ok(())
    });

    Nudge::run(
        &mut conn,
        &dir,
        &mocks.sessions,
        t1 + 10 * 60,
        "orders#167",
        &session,
        "f1,f2",
    )
    .unwrap();
    Nudge::run(
        &mut conn,
        &dir,
        &mocks.sessions,
        t1 + 10 * 60,
        "orders#167",
        &session,
        "f1,f2",
    )
    .unwrap();
    assert_eq!(sent.lock().unwrap().len(), 1);
    assert!(sent.lock().unwrap()[0].contains("f1 waits"));
    assert!(!sent.lock().unwrap()[0].contains("f2"));

    Nudge::run(
        &mut conn,
        &dir,
        &mocks.sessions,
        t2 + 10 * 60,
        "orders#167",
        &session,
        "f1,f2",
    )
    .unwrap();
    Nudge::run(
        &mut conn,
        &dir,
        &mocks.sessions,
        t2 + 10 * 60,
        "orders#167",
        &session,
        "f1,f2",
    )
    .unwrap();
    assert_eq!(sent.lock().unwrap().len(), 2);
    assert!(sent.lock().unwrap()[1].contains("f2 waits"));
    assert!(!sent.lock().unwrap()[1].contains("f1"));
}
