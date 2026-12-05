use std::path::Path;

use prw_core::git::{Files, MockGit};

use crate::pushworld::{World, NOW};

use super::*;

fn clashing(unsaved: &'static [&'static str]) -> MockGit {
    let mut git = MockGit::new();
    git.expect_files().returning(move |_, which| {
        let named: &[&str] = match which {
            Files::Unmerged => &["a.txt"],
            Files::Unsaved => unsaved,
            Files::Staged => &["a.txt", "b.txt"],
            Files::Replayed => &["b.txt"],
            Files::Changed | Files::Tracked => &[],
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
    Stopped::at(&folder, &git).give_up(&world.ctx(NOW), crate::pushworld::KEY);
}
