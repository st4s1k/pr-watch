use std::path::Path;

use prw_core::git::{Files, MockGit};
use prw_pr::lane::DirectCtx;

use crate::pushworld::{Mocks, World, KEY, NOW};

use super::*;

fn clashing(unsaved: &'static [&'static str]) -> MockGit {
    let mut git = MockGit::new();
    git.expect_files().returning(move |_, which| {
        let named: &[&str] = match which {
            Files::Unmerged => &["a.txt"],
            Files::Unsaved => unsaved,
            Files::Staged => &["a.txt", "b.txt"],
            Files::Replayed => &["b.txt"],
            Files::Changed | Files::Deleted | Files::Tracked => &[],
        };
        Ok(named.iter().map(ToString::to_string).collect())
    });
    git
}

#[test]
fn a_rebase_whose_changes_are_its_own_clash_holds_only_the_rebase() {
    let folder = Path::new("acme-orders");
    assert!(Stopped::at(folder, &clashing(&["a.txt"])).holds_only_the_rebase());
    let mine = clashing(&["a.txt", "mine.txt"]);
    assert!(!Stopped::at(folder, &mine).holds_only_the_rebase());
}

#[test]
fn giving_up_aborts_a_rebase_no_session_holds_once() {
    let mut world = World::new("give-up");
    let folder = world.worktree();
    let mut git = MockGit::new();
    git.expect_rebasing().returning(|_| true);
    git.expect_rebase_abort().times(1).returning(|_| Ok(()));
    Stopped::at(&folder, &git).give_up(&world.ctx(NOW), KEY);
}

fn kept_when_unreadable(world: &mut World) {
    let folder = world.worktree();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| true);
    mocks.git.expect_rebase_abort().never();
    let stopped = Stopped::at(&folder, &mocks.git);
    let mut ctx = world.ctx(NOW);
    let ((), direct) = prw_core::log::captured(|| stopped.give_up(&ctx, KEY));
    let ((), in_lane) =
        prw_core::log::captured(|| stopped.give_up_in(&DirectCtx::on(&mut ctx), KEY));
    for lines in [direct, in_lane] {
        assert!(
            matches!(&lines[..], [line] if line.starts_with(&format!("{KEY}: its stopped rebase stays: "))),
            "{lines:?}"
        );
    }
}

#[test]
fn a_stopped_rebase_stays_when_the_sessions_cannot_be_read() {
    let mut world = World::new("stays-sessions");
    world.sessions_unreadable();
    kept_when_unreadable(&mut world);
}

#[test]
fn a_stopped_rebase_stays_when_its_pr_cannot_be_read() {
    let mut world = World::new("stays-pr");
    world.prs_unreadable();
    kept_when_unreadable(&mut world);
}
