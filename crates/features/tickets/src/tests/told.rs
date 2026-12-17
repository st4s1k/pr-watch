use super::*;
use mockall::predicate::{eq, function};
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_store::store;
use prw_types::statedir::StateDir;

fn world(name: &str) -> (Db, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("prw-told-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let sid: prw_types::SessionId = "PRJ-1-plan".parse().unwrap();
    let session = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &session, false).unwrap();
    (conn, path)
}

#[test]
fn a_tell_that_fails_leaves_the_key_untold_for_the_next_check() {
    let (mut conn, path) = world("fail");
    let (ask, _) = Asks::ask(
        &mut conn,
        "PRJ-1",
        "PRJ-1",
        "Add the line",
        "It is missing",
        "PRJ-1-plan",
        1,
    )
    .unwrap();
    let id = ask["id"].as_str().unwrap();
    let created = Asks::edit(&mut conn, id, &[], |one| {
        one["state"] = json!("created");
        one["created"] = json!("PRJ-2");
    })
    .unwrap();

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-1-plan".parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| text.contains("PRJ-2") && text.contains("Waiting on")),
        )
        .returning(|_, _| Err(ClientError::NotRunning("PRJ-1-plan".into())));

    Told::of(&StateDir::new(&path), &sessions, &mut conn).tell(&created);

    assert_eq!(
        Asks::get(&conn, id).unwrap()["told"],
        false,
        "no host answered, so the next check tries again"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_created_ask_is_told_once_to_its_session_with_its_words() {
    let (mut conn, path) = world("once");
    let (ask, _) = Asks::ask(
        &mut conn,
        "PRJ-1",
        "PRJ-1",
        "Add the line",
        "It is missing",
        "PRJ-1-plan",
        1,
    )
    .unwrap();
    let id = ask["id"].as_str().unwrap();
    let created = Asks::edit(&mut conn, id, &[], |one| {
        one["state"] = json!("created");
        one["created"] = json!("PRJ-2");
        one["yours"] = json!(true);
    })
    .unwrap();

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-1-plan".parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| {
                text.contains("PRJ-2 is created for your ask")
                    && text.contains("assigned to your user")
                    && text.contains("Waiting on")
            }),
        )
        .returning(|_, _| Ok(()));

    let dir = StateDir::new(&path);
    let mut told = Told::of(&dir, &sessions, &mut conn);
    told.tell(&created);
    told.tell(&created);

    assert_eq!(Asks::get(&conn, id).unwrap()["told"], true);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_created_ask_for_a_session_at_a_prompt_is_untold_and_goes_once_after_it() {
    let (mut conn, path) = world("prompt");
    let (ask, _) = Asks::ask(
        &mut conn,
        "PRJ-1",
        "PRJ-1",
        "Add the line",
        "It is missing",
        "PRJ-1-plan",
        1,
    )
    .unwrap();
    let id = ask["id"].as_str().unwrap();
    let created = Asks::edit(&mut conn, id, &[], |one| {
        one["state"] = json!("created");
        one["created"] = json!("PRJ-2");
    })
    .unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_send().times(1).returning(|_, _| Ok(()));
    let dir = StateDir::new(&path);
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'waits_for_approval' WHERE id = 'PRJ-1-plan'",
            [],
        )
    })
    .unwrap();

    Told::of(&dir, &sessions, &mut conn).tell(&created);
    let held = Asks::get(&conn, id).unwrap()["told"].clone();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'idle' WHERE id = 'PRJ-1-plan'",
            [],
        )
    })
    .unwrap();
    Told::of(&dir, &sessions, &mut conn).tell(&created);
    Told::of(&dir, &sessions, &mut conn).tell(&created);

    assert_eq!(held, false);
    assert_eq!(Asks::get(&conn, id).unwrap()["told"], true);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
