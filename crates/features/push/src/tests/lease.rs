use prw_core::git::{Failed, MockGit};
use prw_core::reach::Reach;

use super::*;

const OFFLINE: &str = "fatal: unable to access the remote: Could not resolve host: github.com";

fn send(git: &MockGit) -> Result<Sent, Error> {
    let read = "aaaa111".parse().unwrap();
    Sent::send(git, Path::new("worktree"), "topic", &read)
}

fn refused(words: &'static str, now: &'static str) -> MockGit {
    failed_with(Reach::Answered, words, now)
}

fn failed_with(reach: Reach, words: &'static str, now: &'static str) -> MockGit {
    let mut git = MockGit::new();
    git.expect_push_leased()
        .returning(move |_, _, _| Err(Failed::from_reach(reach, words.into())));
    git.expect_remote_head()
        .returning(move |_, _| Ok(now.parse().ok()));
    git
}

#[test]
fn a_branch_moved_since_the_read_is_lost() {
    let mut git = refused("! [rejected] stale info", "cccc333");
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    let sent = send(&git);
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
    let why = send(&failed_with(Reach::Offline, OFFLINE, "aaaa111")).unwrap_err();
    assert_eq!(why.to_string(), OFFLINE);
}

#[test]
fn a_failed_push_whose_remote_head_equals_local_head_is_pushed() {
    let mut git = refused("! [rejected] stale info", "bbbb222");
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    assert_eq!(send(&git).unwrap(), Sent::Pushed);
}

#[test]
fn lease_answers_match_reach_across_failure_table() {
    use prw_core::process::STOPPED;
    let cases = [
        ("timeout", Failed::TimedOut, true),
        (
            "refused",
            Failed::Reach {
                reach: Reach::Offline,
                why: "connection refused".into(),
            },
            true,
        ),
        (
            "reset",
            Failed::Reach {
                reach: Reach::Lost,
                why: "connection reset".into(),
            },
            true,
        ),
        (
            "dns",
            Failed::Reach {
                reach: Reach::Offline,
                why: OFFLINE.into(),
            },
            true,
        ),
        (
            "tls",
            Failed::Reach {
                reach: Reach::Offline,
                why: "tls handshake failure".into(),
            },
            true,
        ),
        (
            "proxy",
            Failed::Reach {
                reach: Reach::Offline,
                why: "could not resolve proxy".into(),
            },
            true,
        ),
        (
            "http401",
            Failed::Reach {
                reach: Reach::Turned,
                why: "HTTP 401".into(),
            },
            true,
        ),
        ("http403", Failed::Said("HTTP 403".into()), false),
        ("http404", Failed::Said("HTTP 404".into()), false),
        (
            "http429",
            Failed::Reach {
                reach: Reach::Turned,
                why: "HTTP 429".into(),
            },
            true,
        ),
        (
            "http502",
            Failed::Reach {
                reach: Reach::Turned,
                why: "HTTP 502".into(),
            },
            true,
        ),
        (
            "rate_limit",
            Failed::Reach {
                reach: Reach::Turned,
                why: "rate limit".into(),
            },
            true,
        ),
        ("stopped", Failed::Halted(format!("git {STOPPED}")), true),
        (
            "http404_timed_out",
            Failed::Said("timed out (HTTP 404)".into()),
            false,
        ),
    ];
    for (name, failed, is_err) in cases {
        let mut git = MockGit::new();
        let mut failed = Some(failed);
        git.expect_push_leased()
            .returning(move |_, _, _| Err(failed.take().unwrap()));
        git.expect_remote_head()
            .returning(|_, _| Ok("aaaa111".parse().ok()));
        let result = send(&git);
        assert_eq!(result.is_err(), is_err, "{name}: {result:?}");
    }
}
