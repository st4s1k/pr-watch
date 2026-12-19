use prw_core::githost::{MockGitHost, Why, Wrote};
use prw_pr::engine::PUSH_NOTE;
use prw_store::keep::Say;

use crate::pushworld::{World, KEY, NOW};

use super::*;

const NOTE: &str = "1. Renamed the helper.";

#[test]
fn a_note_not_posted_is_due_and_the_next_try_posts_it_once() {
    let mut world = World::new("note-due");
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    let mut writes = MockGitHost::new();
    writes
        .expect_comment_once()
        .times(1)
        .returning(|_, _, _| Wrote::Unreached(Why("GitHub is away".into())));
    let repo = world.repo();
    PushNote {
        post: Post::of(&writes),
    }
    .post_kept(&mut world.ctx(NOW), &repo, KEY);
    assert_eq!(
        Say::kept(&world.conn, &Say::note_key(KEY)).unwrap(),
        Some(Say::Due)
    );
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
    let note = PushNote {
        post: Post::of(&writes),
    };
    note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    assert_eq!(
        Say::kept(&world.conn, &Say::note_key(KEY)).unwrap(),
        Some(Say::Posted)
    );
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
}

#[test]
fn a_note_file_that_cannot_be_read_is_refused() {
    let why = PushNote::read("/no/such/folder/words.md").unwrap_err();
    assert_eq!(why.code, 2);
    assert_eq!(why.line.lines().count(), 1, "{}", why.line);
    assert!(why.line.contains("note file"), "{}", why.line);
}
