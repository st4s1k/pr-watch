use prw_core::session::ClientError;
use prw_core::session::Kind;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::keep;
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

fn checked(world: &mut World, mocks: &Mocks) -> bool {
    let state_dir = world.state_dir.clone();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'idle', event_at = ?1",
                [prw_types::clock::now()],
            )
        })
        .unwrap();
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir)).is_ok()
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
