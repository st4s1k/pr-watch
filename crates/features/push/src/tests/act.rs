use prw_core::filelock::FileLock;
use prw_core::git::MockGit;
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;
use prw_pr::pr::Pr;

use crate::pushworld::{picture, World, KEY, NOW};

use super::*;

#[test]
fn the_check_leaves_a_push_another_runner_holds() {
    let mut world = World::new("held-elsewhere");
    world.pr(KEY, Pr::Pushing, picture("read"));
    world.staged(KEY, "read", "read");
    let _held = FileLock::wait(&world.state_dir.push_lock()).unwrap();
    let (git, writes, reads) = (MockGit::new(), MockPrWrites::new(), MockPrReads::new());
    let state_dir = world.state_dir.clone();
    let push = Push::of(&git, &writes, &reads);

    Act::pushes(&mut world.ctx(NOW), &state_dir, &push).unwrap();

    assert_eq!(world.state(KEY), Pr::Pushing);
    assert!(world.staged_heads(KEY).is_some());
}
