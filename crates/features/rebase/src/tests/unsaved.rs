use prw_core::git::{Files, MockGit};
use prw_core::githost::MockGitHost;
use prw_types::prkey::PrKey;

use crate::world::{World, KEY, NOW};

use super::*;

#[test]
fn leftovers_off_the_head_block_a_rebase_with_no_session_there() {
    let mut world = World::behind("leftovers");
    let place = world.worktree();
    let mut git = MockGit::new();
    git.expect_rebasing().returning(|_| false);
    git.expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    git.expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    let branches = MockGitHost::new();
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let tree = Worktree {
        state_dir: &state_dir,
        pr: &pr,
        git: &git,
        branches: &branches,
    };
    assert!(tree.blocks(&world.ctx(NOW), "cccc333"));
    assert!(tree.blocks(&world.ctx(NOW), "0000111"));
    world.session(&place.to_string_lossy());
    assert!(!tree.blocks(&world.ctx(NOW), "cccc333"));
    assert!(!tree.blocks(&world.ctx(NOW), "0000111"));
}
