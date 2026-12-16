use prw_core::githost::{Why, Wrote};
use prw_pr::engine::{PrivateHead, APP_DRAFT};
use prw_pr::picture::{Picture, PrFlags};
use prw_pr::pr::Pr;
use prw_store::keep::Keep;

use crate::world::{commented, picture, Mocks, World, KEY, NOW};

use super::*;

fn drafted(base: Picture) -> Picture {
    Picture {
        flags: PrFlags {
            draft: true,
            ..base.flags
        },
        ..base
    }
}

fn world(name: &str, state: Pr, marked: bool, card: Picture) -> World {
    let world = World::holding(name, state, drafted(card));
    PrivateHead::set(&world.conn, KEY, "aaaa111").unwrap();
    let kept = Keep::on(&world.conn);
    if marked {
        kept.note_put(APP_DRAFT, KEY, "1").unwrap();
    }
    world
}

fn run(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    DraftReady::run(&mut world.ctx(NOW), mocks.fixes(&state_dir)).unwrap();
}

fn mocks_with_ready(times: usize) -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .writes
        .expect_ready()
        .times(times)
        .returning(|_, _| Wrote::Done(String::new()));
    mocks
}

#[test]
fn nothing_left_marks_the_draft_ready_once() {
    let mut world = world("ready-once", Pr::WaitsForApproval, true, picture());
    let mocks = mocks_with_ready(1);

    run(&mut world, &mocks);
    run(&mut world, &mocks);

    assert!(!world.picture().flags.draft);
    assert!(!world.picture().by_app());
}

#[test]
fn an_open_finding_marks_nothing() {
    let mut world = world(
        "open-finding",
        Pr::WaitsForApproval,
        true,
        Picture {
            teammate_comments: 1,
            ..commented()
        },
    );

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());
}

#[test]
fn a_hand_draft_is_never_marked_ready() {
    let mut world = world("hand-draft", Pr::WaitsForApproval, false, picture());

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
}

#[test]
fn a_marked_draft_in_your_call_is_not_marked_ready() {
    let mut world = world("your-call", Pr::YourCall, true, picture());

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());
}

#[test]
fn a_refused_ready_keeps_the_mark_and_is_tried_again() {
    let mut world = world("refused", Pr::WaitsForApproval, true, picture());
    let mut mocks = Mocks::default();
    let mut tries = 0;
    mocks.writes.expect_ready().times(2).returning(move |_, _| {
        tries += 1;
        if tries == 1 {
            Wrote::Refused(Why("not allowed".into()))
        } else {
            Wrote::Done(String::new())
        }
    });

    run(&mut world, &mocks);
    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());

    run(&mut world, &mocks);
    assert!(!world.picture().flags.draft);
}

#[test]
fn a_ready_word_no_session_heard_is_one_error() {
    let mut world = world("no-session", Pr::WaitsForApproval, true, picture());

    run(&mut world, &mocks_with_ready(1));

    let errors = Errors::list(&world.conn, true).unwrap();
    assert!(errors
        .iter()
        .any(|error| error.source == format!("ready-word:{KEY}")));
}

#[test]
fn a_mark_that_ended_by_hand_still_sends_the_ready_word() {
    let mut world = world("by-hand", Pr::WaitsForApproval, false, picture());
    Keep::on(&world.conn)
        .note_put(prw_pr::engine::APP_READY, KEY, "1")
        .unwrap();

    run(&mut world, &mocks_with_ready(0));

    let errors = Errors::list(&world.conn, true).unwrap();
    assert!(errors
        .iter()
        .any(|error| error.source == format!("ready-word:{KEY}")));
    assert!(Keep::on(&world.conn)
        .note_get(prw_pr::engine::APP_READY, KEY)
        .unwrap()
        .is_none());
}

#[test]
fn an_ended_ticket_session_is_resumed_with_the_ready_word() {
    let mut pic = picture();
    pic.ticket = Some("ORD-5".parse().unwrap());
    let mut world = world("ended-session", Pr::WaitsForApproval, true, pic);
    let mut record = prw_sessions::record::Record::new("ORD-5-orders-ticket-chat".parse().unwrap());
    record.kind = prw_core::session::Kind::Chat;
    record.key = prw_sessions::sessionkey::SessionKey::part(
        "ORD-5".parse().unwrap(),
        "orders".parse().unwrap(),
    );
    record.state = "idle".into();
    record.folder = world.folder.to_string_lossy().into();
    record.conversation = Some("conv-1".parse().unwrap());
    prw_sessions::record::Record::claim(&mut world.conn, &record, false).unwrap();
    prw_sessions::record::Record::end_as(&mut world.conn, &record.id, "idle too long").unwrap();

    let mut mocks = mocks_with_ready(1);
    mocks
        .sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_send().returning(|_, _| Ok(()));

    run(&mut world, &mocks);

    let errors = Errors::list(&world.conn, true).unwrap();
    assert!(
        !errors
            .iter()
            .any(|error| error.source == format!("ready-word:{KEY}")),
        "unexpected errors: {errors:?}"
    );
    let resumed = prw_sessions::record::Record::get(
        &world.conn,
        &"ORD-5-orders-ticket-chat".parse().unwrap(),
    )
    .unwrap()
    .unwrap();
    assert_ne!(resumed.state, "ended");
}
