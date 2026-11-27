use std::path::Path;

use prw_core::git::{Failed, MockGit};

use super::*;

fn stopped_with_nothing_unmerged(rounds: usize) -> MockGit {
    let mut git = MockGit::new();
    git.expect_rebase_onto()
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("could not apply".into())));
    git.expect_rebasing().times(rounds).returning(|_| true);
    git.expect_files().returning(|_, _| Ok(Vec::new()));
    git
}

fn start(git: &MockGit) -> Result<Attempt, Error> {
    Attempt::start(git, Path::new("acme-orders"), "origin/main", None)
}

#[test]
fn a_stop_with_no_unmerged_file_continues_until_the_rebase_ends() {
    let mut git = stopped_with_nothing_unmerged(2);
    git.expect_rebasing().returning(|_| false);
    git.expect_rebase_continue().times(1).returning(|_| Ok(()));
    assert_eq!(start(&git).unwrap(), Attempt::Clean);
}

#[test]
fn a_rebase_that_never_ends_is_not_ended() {
    let mut git = stopped_with_nothing_unmerged(101);
    git.expect_rebase_continue()
        .times(100)
        .returning(|_| Ok(()));
    assert!(matches!(start(&git), Err(Error::NotEnded)));
}
