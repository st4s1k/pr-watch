use prw_core::git::MockGit;

use crate::pushworld::{World, BRANCH};

use super::*;

fn yours_with(tip: &'static str, clean: bool, rebasing: Option<String>) -> MockGit {
    let mut git = MockGit::new();
    git.expect_resolve()
        .returning(move |_, name| match name.strip_prefix("refs/heads/") {
            Some(BRANCH) => tip.parse().ok(),
            _ => (name == "FETCH_HEAD")
                .then(|| "bbbb222".parse().ok())
                .flatten(),
        });
    git.expect_worktrees()
        .returning(|dir| vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))]);
    git.expect_rebasing_branch()
        .returning(move |_| rebasing.clone());
    git.expect_clean().returning(move |_| clean);
    git.expect_is_ancestor().returning(|_, _, _| false);
    git
}

fn yours(tip: &'static str, clean: bool) -> MockGit {
    yours_with(tip, clean, None)
}

fn problem(world: &World, git: &MockGit, heads: [&str; 2]) -> Option<String> {
    Local::problem(git, &world.repo(), &world.worktree(), BRANCH, heads)
}

#[test]
fn a_clean_local_branch_at_the_old_head_follows_the_push() {
    let world = World::new("follows");
    let mut git = yours("aaaa111", true);
    git.expect_fetch_branch().times(1).returning(|_, _| Ok(()));
    let place = world.folder.clone();
    git.expect_reset_keep()
        .withf(move |at, new| at == place && new.as_str() == "bbbb222")
        .times(1)
        .returning(|_, _| true);
    let new = "bbbb222".parse().unwrap();
    assert!(Local::follow(&git, &world.repo(), BRANCH, "aaaa111", &new));
}

#[test]
fn a_local_branch_that_is_not_at_the_old_head_is_left_alone_after_the_push() {
    let world = World::new("left-alone");
    let mut git = yours("cccc333", true);
    git.expect_fetch_branch().times(0);
    let new = "bbbb222".parse().unwrap();
    assert!(!Local::follow(&git, &world.repo(), BRANCH, "aaaa111", &new));
}

#[test]
fn a_local_branch_at_the_head_a_rebase_started_from_does_not_hold_the_rebased_push() {
    let world = World::new("rebased-from");
    let git = yours("dddd444", true);
    assert_eq!(problem(&world, &git, ["eeee555", "dddd444"]), None);
}

#[test]
fn commits_not_on_github_hold_the_push_and_it_goes_once_they_are_gone() {
    let world = World::new("own-commits");
    let held = problem(&world, &yours("eeee555", true), ["staged", "dddd444"]);
    let why = format!("your local branch {BRANCH} has commits not on GitHub");
    assert_eq!(held, Some(why));
    let gone = problem(&world, &yours("dddd444", true), ["staged", "dddd444"]);
    assert_eq!(gone, None);
}

#[test]
fn uncommitted_changes_in_your_checkout_of_the_branch_hold_the_push() {
    let world = World::new("uncommitted");
    let held = problem(&world, &yours("read", false), ["staged", "read"]);
    let why = format!("your checkout of {BRANCH} has uncommitted changes");
    assert_eq!(held, Some(why));
}

#[test]
fn a_branch_mid_rebase_is_not_followed() {
    let world = World::new("mid-rebase");
    let mut git = yours_with("aaaa111", true, Some(format!("refs/heads/{BRANCH}")));
    git.expect_fetch_branch().times(0);
    git.expect_reset_keep().times(0);
    let new = "bbbb222".parse().unwrap();
    assert!(!Local::follow(&git, &world.repo(), BRANCH, "aaaa111", &new));
}
