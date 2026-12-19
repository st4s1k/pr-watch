use prw_core::session::Kind;
use prw_pr::pr::Pr;
use prw_sessions::ownstop::{OwnStop, OwnStopMark};
use prw_sessions::record::Record;
use prw_types::SessionId;

use crate::world::{picture, World, KEY, NOW};

fn session(world: &mut World, id: &str, kind: Kind, pr: &str) {
    let sid: SessionId = id.parse().unwrap();
    let record = Record {
        kind,
        pr: pr.into(),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
}

fn state(world: &World, id: &str, to: &str) {
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = ?1 WHERE id = ?2", [to, id]))
        .unwrap();
}

#[test]
fn stalled_shell_gives_back_ended_session_pr_to_fixing() {
    let mut world = World::holding("ended-own-shell", Pr::Fixing, picture());
    world.found("f1");
    session(&mut world, "fix-1", Kind::Fix, KEY);
    state(&world, "fix-1", "idle");
    let mark = OwnStopMark {
        state: OwnStop::WAITS.into(),
        word: "fix".into(),
        tried: None,
    };
    OwnStop::of(&world.conn, "fix-1").put(&mark).unwrap();
    let (state_dir, sessions) = (
        world.state_dir.clone(),
        prw_core::sessions::MockSessions::new(),
    );
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
    assert_eq!(world.why(), "waits for PR Watch's fix");

    state(&world, "fix-1", "ended");
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    assert!(OwnStop::of(&world.conn, "fix-1").get().is_none());
}
