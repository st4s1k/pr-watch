use prw_core::session::Kind;
use prw_pr::pr::Pr;
use prw_sessions::netstop::NetStop;
use prw_sessions::ownstop::{OwnStop, OwnStopMark};
use prw_sessions::record::Record;
use prw_types::SessionId;

use crate::world::{picture, World, KEY, NOW};

fn session(world: &mut World, id: &str, kind: Kind, pr: &str, hosted: bool) {
    let sid: SessionId = id.parse().unwrap();
    let record = Record {
        kind,
        pr: pr.into(),
        host: hosted.then(|| sid.clone()),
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

fn own_waits() -> OwnStopMark {
    OwnStopMark {
        state: OwnStop::WAITS.into(),
        word: "fix".into(),
        tried: None,
    }
}

#[test]
fn a_session_that_ended_while_its_card_waited_for_the_network_gives_the_pr_back() {
    let mut world = World::holding("ended-net", Pr::Fixing, picture());
    world.found("f1");
    session(&mut world, "fix-1", Kind::Fix, KEY, true);
    state(&world, "fix-1", "idle");
    NetStop::of(&world.conn, "fix-1")
        .put(NetStop::WAITS)
        .unwrap();
    let (state_dir, sessions) = (
        world.state_dir.clone(),
        prw_core::sessions::MockSessions::new(),
    );
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
    assert_eq!(world.why(), "waits for the network");

    state(&world, "fix-1", "ended");
    for _ in 0..3 {
        crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    }
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
}

#[test]
fn a_session_that_ended_while_its_card_waited_for_pr_watchs_fix_gives_the_pr_back() {
    let mut world = World::holding("ended-own", Pr::Fixing, picture());
    world.found("f1");
    session(&mut world, "fix-1", Kind::Fix, KEY, true);
    state(&world, "fix-1", "idle");
    OwnStop::of(&world.conn, "fix-1").put(&own_waits()).unwrap();
    let (state_dir, sessions) = (
        world.state_dir.clone(),
        prw_core::sessions::MockSessions::new(),
    );
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
    assert_eq!(world.why(), "waits for PR Watch's fix");

    state(&world, "fix-1", "ended");
    for _ in 0..3 {
        crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    }
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    assert!(OwnStop::of(&world.conn, "fix-1").get().is_none());
}

#[test]
fn an_ended_session_leaves_a_pr_in_your_call_for_another_reason_alone() {
    let mut world = World::holding("ended-other-why", Pr::YourCall, picture());
    session(&mut world, "fix-1", Kind::Fix, KEY, true);
    state(&world, "fix-1", "ended");
    NetStop::of(&world.conn, "fix-1")
        .put(NetStop::WAITS)
        .unwrap();
    let (state_dir, sessions) = (
        world.state_dir.clone(),
        prw_core::sessions::MockSessions::new(),
    );
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
}

#[test]
fn a_non_fix_session_with_an_ownstop_note_only_clears_the_note() {
    let mut world = World::holding("ended-non-fix", Pr::Fixing, picture());
    world.found("f1");
    session(&mut world, "fix-1", Kind::Fix, KEY, true);
    state(&world, "fix-1", "idle");
    OwnStop::of(&world.conn, "fix-1").put(&own_waits()).unwrap();
    let (state_dir, sessions) = (
        world.state_dir.clone(),
        prw_core::sessions::MockSessions::new(),
    );
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
    assert_eq!(world.why(), "waits for PR Watch's fix");

    session(&mut world, "rev-1", Kind::Review, KEY, true);
    state(&world, "rev-1", "ended");
    OwnStop::of(&world.conn, "rev-1").put(&own_waits()).unwrap();
    OwnStop::of(&world.conn, "fix-1").clear().unwrap();
    crate::stalled::Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
    assert!(OwnStop::of(&world.conn, "rev-1").get().is_none());
}
