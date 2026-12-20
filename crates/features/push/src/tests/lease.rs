use prw_core::git::{Failed, MockGit};
use prw_core::reach::Reach;

use super::*;

fn failed_push(remote: &'static str, local: &'static str) -> MockGit {
    let mut git = MockGit::new();
    git.expect_push_leased()
        .returning(|_, _, _| Err(Failed::from_reach(Reach::Answered, "rejected".into())));
    git.expect_remote_head()
        .returning(move |_, _| Ok(remote.parse().ok()));
    git.expect_head()
        .returning(move |_| Ok(local.parse().unwrap()));
    git
}

#[test]
fn sent_shell_skips_remote_on_success_and_checks_remote_on_error() {
    let read = "aaaa111".parse().unwrap();
    let mut ok_git = MockGit::new();
    ok_git
        .expect_push_leased()
        .times(1)
        .returning(|_, _, _| Ok(()));
    ok_git.expect_remote_head().times(0);
    assert_eq!(
        Sent::send(&ok_git, Path::new("worktree"), "topic", &read).unwrap(),
        Sent::Pushed
    );

    let lost_git = failed_push("cccc333", "bbbb222");
    assert_eq!(
        Sent::send(&lost_git, Path::new("worktree"), "topic", &read).unwrap(),
        Sent::Lost
    );
}

#[test]
fn a_push_error_with_the_remote_at_my_head_is_pushed() {
    let read = "aaaa111".parse().unwrap();
    let git = failed_push("bbbb222", "bbbb222");
    assert_eq!(
        Sent::send(&git, Path::new("worktree"), "topic", &read).unwrap(),
        Sent::Pushed
    );
}
