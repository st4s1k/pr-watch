use prw_core::git::{Failed, MockGit};

use crate::pushworld::{World, BRANCH};

use super::*;

const UNREAD: &str = "unable to read the worktree list";
const NO_ANSWER: &str = "git could not start";

type Listing = Result<Vec<(PathBuf, Option<String>)>, Failed>;
type Rebased = Result<Option<String>, Failed>;

fn yours_where(
    tip: &'static str,
    clean: bool,
    rebasing: impl Fn() -> Rebased + Send + 'static,
    places: impl Fn(&Path) -> Listing + Send + 'static,
) -> MockGit {
    let mut git = MockGit::new();
    git.expect_resolve()
        .returning(move |_, name| match name.strip_prefix("refs/heads/") {
            Some(BRANCH) => tip.parse().ok(),
            _ => (name == "FETCH_HEAD")
                .then(|| "bbbb222".parse().ok())
                .flatten(),
        });
    git.expect_worktrees().returning(places);
    git.expect_rebasing_branch().returning(move |_| rebasing());
    git.expect_clean().returning(move |_| clean);
    git.expect_is_ancestor().returning(|_, _, _| false);
    git
}

fn yours_with(tip: &'static str, clean: bool, rebasing: Option<String>) -> MockGit {
    let answer = move || Ok(rebasing.clone());
    yours_where(tip, clean, answer, |dir| {
        Ok(vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))])
    })
}

fn unread(tip: &'static str) -> MockGit {
    let listing = |_: &Path| Err(Failed::Said(UNREAD.into()));
    yours_where(tip, true, || Ok(None), listing)
}

fn rebase_unread(tip: &'static str) -> MockGit {
    let rebasing = || Err(Failed::Said(NO_ANSWER.into()));
    yours_where(tip, true, rebasing, |dir| Ok(vec![(dir.into(), None)]))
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

#[test]
fn a_branch_checked_out_nowhere_moves_to_the_pushed_head() {
    let world = World::new("nowhere");
    let mut git = yours_where("aaaa111", true, || Ok(None), |_| Ok(Vec::new()));
    git.expect_fetch_branch().times(1).returning(|_, _| Ok(()));
    git.expect_reset_keep().times(0);
    git.expect_move_branch()
        .withf(|_, branch, new, old| {
            branch == BRANCH && new.as_str() == "bbbb222" && old.as_str() == "aaaa111"
        })
        .times(1)
        .returning(|_, _, _, _| true);
    let new = "bbbb222".parse().unwrap();
    assert!(Local::follow(&git, &world.repo(), BRANCH, "aaaa111", &new));
}

#[test]
fn a_branch_whose_checkouts_git_could_not_list_is_not_followed() {
    let world = World::new("unread-follow");
    let mut git = unread("aaaa111");
    git.expect_fetch_branch().returning(|_, _| Ok(()));
    git.expect_move_branch().times(0);
    git.expect_reset_keep().times(0);
    let new = "bbbb222".parse().unwrap();
    assert!(!Local::follow(&git, &world.repo(), BRANCH, "aaaa111", &new));
}

#[test]
fn checkouts_git_could_not_list_hold_the_push_with_the_branch_and_the_reason() {
    let world = World::new("unread-hold");
    let held = problem(&world, &unread("read"), ["staged", "read"]).unwrap_or_default();
    assert!(held.contains(BRANCH), "{held}");
    assert!(held.contains(UNREAD), "{held}");
}

#[test]
fn a_branch_git_could_not_say_you_are_rebasing_is_not_followed() {
    let world = World::new("rebase-unread-follow");
    let mut git = rebase_unread("aaaa111");
    git.expect_fetch_branch().returning(|_, _| Ok(()));
    git.expect_move_branch().times(0);
    git.expect_reset_keep().times(0);
    let new = "bbbb222".parse().unwrap();
    assert!(!Local::follow(&git, &world.repo(), BRANCH, "aaaa111", &new));
}

#[test]
fn a_rebase_git_could_not_tell_of_holds_the_push_with_the_branch_and_the_reason() {
    let world = World::new("rebase-unread-hold");
    let held = problem(&world, &rebase_unread("read"), ["staged", "read"]).unwrap_or_default();
    assert!(held.contains(BRANCH), "{held}");
    assert!(held.contains(NO_ANSWER), "{held}");
}
