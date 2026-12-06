use prw_core::branches::MockBranches;
use prw_core::filelock::FileLock;
use prw_core::git::MockGit;
use prw_core::programs::MockPrograms;
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;
use prw_core::sessions::MockSessions;
use prw_pr::pr::Pr;

use crate::pushworld::{picture, World, KEY, NOW};

use super::*;

#[test]
fn the_check_leaves_a_push_another_runner_holds() {
    let mut world = World::new("held-elsewhere");
    world.pr(KEY, Pr::Pushing, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    let _held = FileLock::wait(&world.state_dir.push_lock()).unwrap();
    let (git, writes, reads, branches) = (
        MockGit::new(),
        MockPrWrites::new(),
        MockPrReads::new(),
        MockBranches::new(),
    );
    let state_dir = world.state_dir.clone();
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let push = Push::of(&git, &writes, &reads, &branches, &sessions, &programs, None);

    Act::pushes(&mut world.ctx(NOW), &state_dir, &push).unwrap();

    assert_eq!(world.state(KEY), Pr::Pushing);
    assert!(world.staged_heads(KEY).is_some());
}
