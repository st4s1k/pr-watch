use prw_core::git::MockGit;
use prw_pr::pr::Pr;
use prw_store::pushoutcome::PushOutcome;

use crate::pushworld::{picture, World, BRANCH, KEY, NOW};

use super::*;

#[test]
fn stage_shell_stages_fixes_and_holds_when_checkout_is_dirty() {
    let mut world = World::new("stage-shell");
    world.pr(KEY, Pr::Fixing, picture("aaaa111"));
    prw_store::keep::Keep::on(&world.conn)
        .put_switch(KEY, "auto_push", true)
        .unwrap();
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_staged().returning(|_| Ok(true));
    git.expect_resolve().returning(|_, _| None);
    git.expect_worktrees()
        .returning(|dir| Ok(vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))]));
    git.expect_rebasing_branches().returning(|_| Ok(Vec::new()));
    git.expect_clean().returning(|_| false);
    let mocks = crate::pushworld::Mocks {
        git,
        ..crate::pushworld::Mocks::default()
    };
    let state_dir = world.state_dir.clone();
    let folder = world.worktree().to_string_lossy().into_owned();
    let pr: PrKey = KEY.parse().unwrap();
    let staged = mocks
        .parts()
        .stage()
        .run(
            &mut world.ctx(NOW),
            &state_dir,
            &pr,
            Some(&folder),
            None,
            false,
        )
        .unwrap();
    assert_eq!(staged.outcome, "held");
    assert_eq!(PushOutcome::of(world.ctx(NOW).conn, KEY), None);
}
