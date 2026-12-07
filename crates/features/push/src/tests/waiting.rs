use prw_pr::picture::Thread;
use prw_pr::pr::Pr;
use prw_store::keep;

use crate::pushworld::{picture, World, KEY, NOW};

use super::*;

#[test]
fn a_not_changed_reply_with_no_push_due_says_it_posts_at_the_next_check() {
    let mut world = World::new("waiting-next-check");
    let mut pic = picture("head");
    pic.threads = vec![Thread {
        id: "t-1".into(),
        by: "ann".into(),
        body: "why?".into(),
        ..Thread::default()
    }];
    world.pr(KEY, Pr::Fixing, pic);
    keep::Keep::on(&world.conn)
        .note_put(
            "said",
            &format!("{KEY}/t-1"),
            "not changed: outside the ticket",
        )
        .unwrap();
    keep::Replies::on(&world.conn)
        .put(KEY, "t-1", "Not in this PR.", NOW)
        .unwrap();
    let state_dir = world.state_dir.clone();

    let lines = Tally::lines(&world.ctx(NOW), &state_dir, KEY).unwrap();

    assert!(
        lines.contains(&"reply in t-1: written, posts at the next check".to_string()),
        "{lines:?}"
    );
}
