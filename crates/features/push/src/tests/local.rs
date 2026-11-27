use prw_core::git::MockGit;

use crate::pushworld::{World, BRANCH};

use super::*;

fn yours(tip: &'static str, clean: bool) -> MockGit {
    let mut git = MockGit::new();
    git.expect_resolve()
        .returning(move |_, name| match name.strip_prefix("refs/heads/") {
            Some(BRANCH) => Some(tip.into()),
            _ => (name == "FETCH_HEAD").then(|| "new".into()),
        });
    git.expect_worktrees()
        .returning(|dir| vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))]);
    git.expect_rebasing_branch().returning(|_| None);
    git.expect_clean().returning(move |_| clean);
    git.expect_is_ancestor().returning(|_, _, _| false);
    git
}

fn problem(world: &World, git: &MockGit, heads: [&str; 2]) -> Option<String> {
    Local::problem(git, &world.repo(), &world.worktree(), BRANCH, heads)
}

#[test]
fn a_clean_local_branch_at_the_old_head_follows_the_push() {
    let world = World::new("follows");
    let mut git = yours("old", true);
    git.expect_fetch_branch().times(1).returning(|_, _| Ok(()));
    let place = world.folder.clone();
    git.expect_reset_keep()
        .withf(move |at, new| at == place && new == "new")
        .times(1)
        .returning(|_, _| true);
    assert!(Local::follow(&git, &world.repo(), BRANCH, "old", "new"));
}

#[test]
fn a_local_branch_that_is_not_at_the_old_head_is_left_alone_after_the_push() {
    let world = World::new("left-alone");
    let mut git = yours("older", true);
    git.expect_fetch_branch().times(0);
    assert!(!Local::follow(&git, &world.repo(), BRANCH, "old", "new"));
}

#[test]
fn a_local_branch_at_the_head_a_rebase_started_from_does_not_hold_the_rebased_push() {
    let world = World::new("rebased-from");
    let git = yours("read", true);
    assert_eq!(problem(&world, &git, ["rebased", "read"]), None);
}

#[test]
fn commits_not_on_github_hold_the_push_and_it_goes_once_they_are_gone() {
    let world = World::new("own-commits");
    let held = problem(&world, &yours("mine", true), ["staged", "read"]);
    let why = format!("your local branch {BRANCH} has commits not on GitHub");
    assert_eq!(held, Some(why));
    let gone = problem(&world, &yours("read", true), ["staged", "read"]);
    assert_eq!(gone, None);
}

#[test]
fn uncommitted_changes_in_your_checkout_of_the_branch_hold_the_push() {
    let world = World::new("uncommitted");
    let held = problem(&world, &yours("read", false), ["staged", "read"]);
    let why = format!("your checkout of {BRANCH} has uncommitted changes");
    assert_eq!(held, Some(why));
}
