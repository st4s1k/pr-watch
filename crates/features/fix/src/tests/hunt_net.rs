use prw_core::session::ClientError;
use prw_core::session::Kind;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::store::params;
use prw_types::SessionId;

use crate::act::Act;
use crate::world::{picture, Mocks, World, NOW};

const OTHER: &str = "orders#168";

fn session(world: &mut World, id: &str, pr: &str, hosted: bool) {
    let sid: SessionId = id.parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: pr.into(),
        host: hosted.then(|| sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
}

fn checked(world: &mut World, mocks: &Mocks) {
    checked_in(world, mocks, "idle");
}

fn checked_in(world: &mut World, mocks: &Mocks, state: &str) {
    let state_dir = world.state_dir.clone();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?2, event_at = ?1",
                params![prw_types::clock::now(), state],
            )
        })
        .unwrap();
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));
}

fn other_waits_for_github(world: &World) {
    let facts = serde_json::to_string(&Picture {
        key: OTHER.into(),
        mine: true,
        ..picture()
    })
    .unwrap();
    let keep = keep::Keep::on(&world.conn);
    keep.put_picture(PR, OTHER, NOW, &facts).unwrap();
    keep.note_put("net", &format!("{OTHER}/push"), "offline")
        .unwrap();
}

#[test]
fn a_session_that_could_not_be_told_github_is_back_is_told_at_the_next_check() {
    let mut world = World::new("hunt-net");
    other_waits_for_github(&world);
    session(&mut world, "fix-2", OTHER, true);
    let mut down = Mocks::default();
    down.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    down.sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Err(ClientError::NotRunning("fix-2".into())));
    checked(&mut world, &down);
    down.sessions.checkpoint();
    let mut up = Mocks::default();
    up.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    up.sessions.expect_send().times(1).returning(|_, _| Ok(()));
    checked(&mut world, &up);
}

#[test]
fn a_session_at_a_prompt_is_not_told_github_is_back_until_the_prompt_is_answered() {
    let mut world = World::new("hunt-net-prompt");
    other_waits_for_github(&world);
    session(&mut world, "fix-2", OTHER, true);
    let mut held = Mocks::default();
    held.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    held.sessions.expect_send().never();
    checked_in(&mut world, &held, "waits_for_approval");
    let kept = keep::Keep::on(&world.conn).notes("net").unwrap().len();
    let mut up = Mocks::default();
    up.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    up.sessions.expect_send().times(1).returning(|_, _| Ok(()));
    checked(&mut world, &up);
    checked(&mut world, &up);

    assert_eq!(kept, 1);
}

#[test]
fn a_session_that_cannot_be_read_is_told_github_is_back_once_it_is_read_again() {
    let mut world = World::new("hunt-net-unread");
    other_waits_for_github(&world);
    session(&mut world, "fix-2", OTHER, true);
    world.session_kind("fix-2", "unread");
    let mut unread = Mocks::default();
    unread
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    unread.sessions.expect_send().never();
    checked(&mut world, &unread);
    let kept = keep::Keep::on(&world.conn).notes("net").unwrap();
    assert_eq!(kept, [(format!("{OTHER}/push"), "offline".to_string())]);

    world.session_kind("fix-2", "fix");
    let mut up = Mocks::default();
    up.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    up.sessions
        .expect_send()
        .withf(|_, text| text.contains("GitHub answers again. Finish the push of orders#168"))
        .times(1)
        .returning(|_, _| Ok(()));
    checked(&mut world, &up);
    checked(&mut world, &up);

    assert_eq!(keep::Keep::on(&world.conn).notes("net").unwrap(), []);
}

#[test]
fn a_session_you_stopped_telling_is_not_told_github_is_back() {
    let mut world = World::new("hunt-net-stopped");
    other_waits_for_github(&world);
    session(&mut world, "fix-2", OTHER, true);
    crate::tell::Tell::of("fix-2", OTHER)
        .stop(&mut world.conn)
        .unwrap();
    let mut up = Mocks::default();
    up.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    up.sessions.expect_send().never();

    checked(&mut world, &up);

    assert_eq!(keep::Keep::on(&world.conn).notes("net").unwrap(), []);
}
