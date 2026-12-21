use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_pr::pr::Pr;
use prw_sessions::ownstop::{OwnStop, OwnStopMark};
use prw_sessions::record::Record;
use prw_store::testhelp::TestDb;
use prw_types::SessionId;

use crate::rules::act::OWN_WAITS_WHY;
use crate::stalled::Stalled;
use crate::world::{picture, World, KEY, NOW};

const ID: &str = "fix-1";

fn waiting(name: &str) -> World {
    let mut world = World::holding(name, Pr::Fixing, picture());
    world.found("f1");
    world.enter(Pr::YourCall, OWN_WAITS_WHY);
    let sid: SessionId = ID.parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'idle' WHERE id = ?1", [ID]))
        .unwrap();
    OwnStop::of(&world.conn, ID)
        .put(&OwnStopMark {
            state: OwnStop::WAITS.into(),
            word: "settled".into(),
            tried: None,
        })
        .unwrap();
    world
}

fn told_once() -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .withf(|_, text| text.contains("go on"))
        .times(1)
        .returning(|_, _| Ok(()));
    sessions
}

fn told_at_now() -> Option<OwnStopMark> {
    Some(OwnStopMark {
        state: OwnStop::TOLD.into(),
        word: "settled".into(),
        tried: Some(NOW),
    })
}

#[test]
fn a_fix_session_stopped_on_the_apps_own_error_is_told_to_go_on_once() {
    let mut world = waiting("own-go-on");
    let (state_dir, sessions) = (world.state_dir.clone(), told_once());

    Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    assert_eq!(OwnStop::of(&world.conn, ID).get(), told_at_now());

    Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(OwnStop::of(&world.conn, ID).get(), told_at_now());
}

#[test]
fn a_move_back_to_fixing_that_fails_still_marks_the_session_told() {
    let mut world = waiting("own-go-on-stuck");
    TestDb::refuse_inserts(&world.state_dir.db(), "moves", "database is locked").unwrap();
    let (state_dir, sessions) = (world.state_dir.clone(), told_once());

    let first = Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions);
    assert_eq!(OwnStop::of(&world.conn, ID).get(), told_at_now());
    assert!(first.is_ok(), "{first:?}");
    assert_eq!(world.state(), Pr::YourCall);

    Stalled::run(&mut world.ctx(NOW), &state_dir, &sessions).unwrap();
    assert_eq!(OwnStop::of(&world.conn, ID).get(), told_at_now());
}
