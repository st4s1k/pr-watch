use prw_core::githost::{Why, Wrote};
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;

use crate::pushworld::{World, KEY, NOW};

use super::*;

const NOTE: &str = "1. Renamed the helper.";

#[test]
fn a_note_not_posted_is_due_and_the_next_try_posts_it_once() {
    let mut world = World::new("note-due");
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    let (mut writes, reads) = (MockPrWrites::new(), MockPrReads::new());
    writes
        .expect_comment_open()
        .times(1)
        .returning(|_, _, _| Wrote::Unreached(Why("GitHub is away".into())));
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
        post: Post {
            writes: &writes,
            reads: &reads,
            account: None,
        },
    };
    let repo = world.repo();
    note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    assert_eq!(world.note(PUSH_NOTE_DUE, KEY).as_deref(), Some("1"));
    note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
    assert_eq!(world.note(PUSH_NOTE_DUE, KEY), None);
}

#[test]
fn a_note_file_that_cannot_be_read_is_refused() {
    let why = PushNote::read("/no/such/folder/words.md").unwrap_err();
    assert_eq!(why.code, 2);
    assert_eq!(why.line.lines().count(), 1, "{}", why.line);
    assert!(why.line.contains("note file"), "{}", why.line);
}
