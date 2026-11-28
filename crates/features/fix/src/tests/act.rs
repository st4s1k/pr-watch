use prw_core::git::Failed;
use prw_pr::pr::Pr;

use crate::world::{commented, Mocks, World, NOW};

use super::*;

fn checked(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir)).unwrap();
}

#[test]
fn the_third_failed_fix_start_puts_the_pr_in_your_call_with_the_reason() {
    let mut world = World::holding("third", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    let mut mocks = Mocks::default();
    mocks
        .branches
        .expect_clone_repo()
        .times(3)
        .returning(|_, _| Err(Failed::Said("could not clone".into())));

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::Fixing, "two failures retry");
    assert_eq!(world.note("fixfails", &job).as_deref(), Some("2"));

    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::YourCall);
    let why = world.why();
    assert!(
        why.starts_with("The fix session did not start 3 times: orders: could not clone"),
        "{why}"
    );
}
