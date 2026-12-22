use prw_core::session::Kind;
use prw_pr::pr::Pr;
use prw_sessions::netstop::NetStop;
use prw_sessions::ownstop::{OwnStop, OwnStopMark};
use prw_sessions::record::Record;
use prw_sessions::tail::Call;
use prw_store::testhelp::TestDb;
use prw_types::SessionId;

use crate::rules::act::OWN_WAITS_WHY;
use crate::stalled::Stalled;
use crate::world::{picture, Mocks, World, FIRST, KEY, NOW};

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

fn told_once() -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_send()
        .withf(|_, text| text.contains("go on"))
        .times(1)
        .returning(|_, _| Ok(()));
    mocks
}

fn told_at_now() -> OwnStopMark {
    OwnStopMark {
        state: OwnStop::TOLD.into(),
        word: "settled".into(),
        tried: Some(NOW),
    }
}

#[test]
fn a_fix_session_stopped_on_the_apps_own_error_is_told_to_go_on_once() {
    let mut world = waiting("own-go-on");
    let (state_dir, mocks) = (world.state_dir.clone(), told_once());

    Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions).unwrap();
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    assert_eq!(OwnStop::of(&world.conn, ID).get(), Some(told_at_now()));

    Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions).unwrap();
    assert_eq!(OwnStop::of(&world.conn, ID).get(), Some(told_at_now()));
}

#[test]
fn a_session_that_cannot_be_read_does_not_stop_the_go_on_of_the_next() {
    let mut world = waiting("own-go-on-next");
    let unread: SessionId = "fix-0".parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: FIRST.into(),
        ..Record::new(unread)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    world.session_kind("fix-0", "unread");
    NetStop::of(&world.conn, "fix-0")
        .put(NetStop::TOLD)
        .unwrap();
    let waits = OwnStop::of(&world.conn, ID).get().unwrap();
    OwnStop::of(&world.conn, "fix-0").put(&waits).unwrap();
    let (state_dir, mocks) = (world.state_dir.clone(), told_once());

    let (done, lines) =
        prw_core::log::captured(|| Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions));

    done.unwrap();
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    let named = lines.iter().filter(|line| line.starts_with("fix-0: "));
    assert_eq!(named.count(), 2, "{lines:?}");
}

fn back_at_now() -> OwnStopMark {
    OwnStopMark {
        state: OwnStop::BACK.into(),
        ..told_at_now()
    }
}

fn told_while_moves_fail(name: &str, mocks: &Mocks) -> World {
    let mut world = waiting(name);
    TestDb::refuse_inserts(&world.state_dir.db(), "moves", "database is locked").unwrap();
    let state_dir = world.state_dir.clone();
    let first = Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions);
    assert!(first.is_ok(), "{first:?}");
    assert_eq!(world.state(), Pr::YourCall);
    world
}

#[test]
fn a_move_back_to_fixing_that_fails_is_tried_again_and_the_session_is_told_once() {
    let mocks = told_once();
    let mut world = told_while_moves_fail("own-go-on-again", &mocks);
    assert_eq!(OwnStop::of(&world.conn, ID).get(), Some(back_at_now()));

    TestDb::accept_inserts(&world.state_dir.db(), "moves").unwrap();
    let state_dir = world.state_dir.clone();
    Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions).unwrap();
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    assert_eq!(OwnStop::of(&world.conn, ID).get(), Some(told_at_now()));
}

#[test]
fn a_good_turn_after_a_failed_move_still_brings_the_pr_back_to_fixing() {
    let mocks = told_once();
    let mut world = told_while_moves_fail("own-go-on-good-turn", &mocks);
    let good = Call {
        what: "Bash {\"command\":\"ticket-workflow settled\"}".into(),
        error: false,
        result: "ok".into(),
        ..Call::default()
    };
    OwnStop::of(&world.conn, ID)
        .turn_ended(Some(&good))
        .unwrap();

    TestDb::accept_inserts(&world.state_dir.db(), "moves").unwrap();
    let state_dir = world.state_dir.clone();
    Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions).unwrap();
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
    assert_eq!(OwnStop::of(&world.conn, ID).get(), Some(told_at_now()));
}

#[test]
fn a_move_that_fails_again_keeps_its_note_and_types_no_second_go_on() {
    let mocks = told_once();
    let mut world = told_while_moves_fail("own-go-on-stuck", &mocks);

    let state_dir = world.state_dir.clone();
    let _ = Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions);
    assert_eq!(world.state(), Pr::YourCall);
    assert_eq!(OwnStop::of(&world.conn, ID).get(), Some(back_at_now()));
}

#[test]
fn a_stop_that_cannot_be_read_sends_no_go_on_and_keeps_its_note() {
    let mut world = waiting("own-stop-unread");
    prw_sessions::tell::Tell::of(ID, KEY)
        .stop(&mut world.conn)
        .unwrap();
    TestDb::hide_note(&world.conn, "tellstopped", KEY).unwrap();
    let kept = OwnStop::of(&world.conn, ID).get();
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();
    let state_dir = world.state_dir.clone();

    let (done, lines) =
        prw_core::log::captured(|| Stalled::run(&mut world.ctx(NOW), &state_dir, &mocks.sessions));

    done.unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(kept.is_some());
    assert_eq!(OwnStop::of(&world.conn, ID).get(), kept);
}
