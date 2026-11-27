use prw_core::git::{Failed, MockGit};

use super::*;

const OFFLINE: &str = "fatal: unable to access the remote: Could not resolve host: github.com";

fn send(git: &MockGit) -> Result<Sent, Error> {
    Sent::send(git, Path::new("worktree"), "topic", "read")
}

fn refused(words: &'static str, now: &'static str) -> MockGit {
    let mut git = MockGit::new();
    git.expect_push_leased()
        .returning(move |_, _, _| Err(Failed::Said(words.into())));
    git.expect_remote_head()
        .returning(move |_, _| Ok(Some(now.into())));
    git
}

#[test]
fn a_branch_moved_since_the_read_is_lost() {
    let sent = send(&refused("! [rejected] stale info", "theirs"));
    assert_eq!(sent.unwrap(), Sent::Lost);
}

#[test]
fn a_push_that_went_through_reads_no_remote_head() {
    let mut git = MockGit::new();
    git.expect_push_leased()
        .times(1)
        .returning(|_, _, _| Ok(()));
    git.expect_remote_head().times(0);
    assert_eq!(send(&git).unwrap(), Sent::Pushed);
}

#[test]
fn a_refusal_that_reaches_nobody_is_an_error_not_refused() {
    let why = send(&refused(OFFLINE, "read")).unwrap_err();
    assert_eq!(why.to_string(), OFFLINE);
}
