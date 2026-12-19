use prw_core::git::{Failed, MockGit};
use prw_core::reach::Reach;

use super::*;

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

    let mut lost_git = MockGit::new();
    lost_git
        .expect_push_leased()
        .returning(|_, _, _| Err(Failed::from_reach(Reach::Answered, "rejected".into())));
    lost_git
        .expect_remote_head()
        .returning(|_, _| Ok("cccc333".parse().ok()));
    lost_git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    assert_eq!(
        Sent::send(&lost_git, Path::new("worktree"), "topic", &read).unwrap(),
        Sent::Lost
    );
}
