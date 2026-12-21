use std::path::Path;

use prw_core::git::{Failed, MockGit};

use super::*;

fn stopped() -> MockGit {
    let mut git = MockGit::new();
    git.expect_rebase_onto()
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("could not apply".into())));
    git.expect_rebasing().never();
    git.expect_files().returning(|_, _| Ok(Vec::new()));
    git
}

fn stopped_with_nothing_unmerged(rounds: usize) -> MockGit {
    let mut git = stopped();
    git.expect_rebase_open()
        .times(rounds)
        .returning(|_| Ok(true));
    git
}

fn start(git: &MockGit) -> Result<Attempt, Error> {
    Attempt::start(git, Path::new("acme-orders"), "origin/main", None)
}

#[test]
fn a_stop_with_no_unmerged_file_continues_until_the_rebase_ends() {
    let mut git = stopped_with_nothing_unmerged(2);
    git.expect_rebase_open().returning(|_| Ok(false));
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

fn git_cannot_say() -> Result<bool, Failed> {
    Err(Failed::Said("fatal: cannot run git".into()))
}

#[test]
fn a_stop_where_git_cannot_say_whether_a_rebase_is_open_is_an_error_never_clean() {
    let mut git = stopped();
    git.expect_rebase_open().returning(|_| git_cannot_say());
    git.expect_rebase_continue().never();
    assert!(matches!(start(&git), Err(Error::Git(_))));
}

#[test]
fn a_failed_continue_then_no_answer_from_git_is_an_error_never_clean() {
    let mut git = stopped_with_nothing_unmerged(2);
    git.expect_rebase_open().returning(|_| git_cannot_say());
    git.expect_rebase_continue()
        .times(1)
        .returning(|_| Err(Failed::Halted("halted".into())));
    let carried = start(&git);
    assert!(matches!(carried, Err(Error::Git(_))), "{carried:?}");
}
