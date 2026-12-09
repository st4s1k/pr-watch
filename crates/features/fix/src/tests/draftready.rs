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
    let mut world = world("ready-once", Pr::WaitsForGitHub, true, picture());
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
        Pr::WaitsForGitHub,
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
    let mut world = world("hand-draft", Pr::WaitsForGitHub, false, picture());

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
    let mut world = world("refused", Pr::WaitsForGitHub, true, picture());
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
    let mut world = world("no-session", Pr::WaitsForGitHub, true, picture());

    run(&mut world, &mocks_with_ready(1));

    let errors = Errors::list(&world.conn, true).unwrap();
    assert!(errors
        .iter()
        .any(|error| error.source == format!("ready-word:{KEY}")));
}

#[test]
fn a_mark_that_ended_by_hand_still_sends_the_ready_word() {
    let mut world = world("by-hand", Pr::WaitsForGitHub, false, picture());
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
