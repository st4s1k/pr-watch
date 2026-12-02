use prw_pr::pr::Pr;

use crate::items::Items;
use crate::world::{commented, World, KEY, NOW};

use super::*;

#[test]
fn your_call_sets_the_note_comment_your_call_set() {
    let mut world = World::holding("your-call", Pr::Fixing, commented());
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let why = "a matter of taste";
    Comments::your_call(&mut world.ctx(NOW), &state_dir, &pr, "t-1", why, None).unwrap();
    assert_eq!(
        world.said("t-1").as_deref(),
        Some("your call: a matter of taste")
    );
}

#[test]
fn a_your_call_reply_that_promises_later_work_is_refused() {
    let mut world = World::holding("your-call-promise", Pr::Fixing, commented());
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let reply = Some("I'll look at it later");
    let refused = Comments::your_call(&mut world.ctx(NOW), &state_dir, &pr, "t-1", "taste", reply)
        .unwrap_err();
    assert!(refused.line.contains("--message-file"), "{}", refused.line);
    assert_eq!(world.said("t-1"), None);
}

#[test]
fn a_drafted_reply_that_promises_later_work_is_refused_and_a_plain_one_is_kept() {
    let mut world = World::holding("draft-promise", Pr::Fixing, commented());
    let pr: PrKey = KEY.parse().unwrap();
    let ctx = &mut world.ctx(NOW);
    let refused = Items::reply(ctx, &pr, "t-1", "Fixed in the next push.").unwrap_err();
    assert!(refused.line.contains("--message-file"), "{}", refused.line);
    Items::reply(ctx, &pr, "t-1", "Moved the enum.").unwrap();
}
