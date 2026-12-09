use prw_core::githost::MockGitHost;
use prw_core::githost::{Why, Wrote};
use prw_core::prwrites::MockPrWrites;
use prw_pr::engine::PUSH_NOTE;
use prw_store::keep::Say;

use crate::pushworld::{World, KEY, NOW};

use super::*;

const NOTE: &str = "1. Renamed the helper.";

fn noted(name: &str) -> World {
    let mut world = World::new(name);
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    world
}

fn tried(world: &mut World, writes: &MockPrWrites, times: usize) {
    let reads = MockGitHost::new();
    let note = PushNote {
        post: Post {
            writes,
            reads: &reads,
            account: None,
        },
    };
    let repo = world.repo();
    for _ in 0..times {
        note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    }
}

fn state(world: &World) -> Option<Say> {
    Say::kept(&world.conn, &Say::note_key(KEY)).unwrap()
}

#[test]
fn a_note_not_posted_is_due_and_the_next_try_posts_it_once() {
    let mut world = noted("note-due");
    let mut writes = MockPrWrites::new();
    writes
        .expect_comment_once()
        .times(1)
        .returning(|_, _, _| Wrote::Unreached(Why("GitHub is away".into())));
    tried(&mut world, &writes, 1);
    assert_eq!(state(&world), Some(Say::Due));
    writes.checkpoint();
    writes
        .expect_comment_once()
        .withf(|_, number, body| {
            *number == prw_types::PrNumber::new(167)
                && body.starts_with(MARKER)
                && body.contains(NOTE)
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    tried(&mut world, &writes, 2);
    assert_eq!(state(&world), Some(Say::Posted));
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
}

#[test]
fn a_push_note_already_on_github_is_not_posted_again() {
    let mut world = noted("note-there");
    let mut writes = MockPrWrites::new();
    writes
        .expect_comment_once()
        .withf(|_, _, body| body.starts_with(MARKER))
        .times(1)
        .returning(|_, _, _| Wrote::Already);

    tried(&mut world, &writes, 2);

    assert_eq!(state(&world), Some(Say::Posted));
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
}

#[test]
fn a_note_file_that_cannot_be_read_is_refused() {
    let why = PushNote::read("/no/such/folder/words.md").unwrap_err();
    assert_eq!(why.code, 2);
    assert_eq!(why.line.lines().count(), 1, "{}", why.line);
    assert!(why.line.contains("note file"), "{}", why.line);
}
