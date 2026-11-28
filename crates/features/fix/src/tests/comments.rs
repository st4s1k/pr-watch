use prw_pr::pr::Pr;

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
