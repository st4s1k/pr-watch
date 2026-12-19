use prw_core::reach::Reach;
use prw_types::CommitSha;

use super::*;

const OFFLINE: &str = "fatal: unable to access the remote: Could not resolve host: github.com";

fn sha(s: &str) -> CommitSha {
    s.parse().unwrap()
}

#[test]
fn push_ok_skips_remote_and_branch_move_without_matching_local_is_lost() {
    let read = sha("aaaa111");
    assert_eq!(
        LeaseRule::classify_push(None, None, None, &read).unwrap(),
        Sent::Pushed
    );

    let err = LeaseFailure {
        words: "! [rejected] stale info".into(),
        unanswered: false,
    };
    let remote = sha("cccc333");
    let local = sha("bbbb222");
    assert_eq!(
        LeaseRule::classify_push(Some(&err), Some(&remote), Some(&local), &read).unwrap(),
        Sent::Lost
    );

    assert_eq!(
        LeaseRule::classify_push(Some(&err), Some(&local), Some(&local), &read).unwrap(),
        Sent::Pushed
    );
}

#[test]
fn lease_answers_match_reach_across_failure_table() {
    use prw_core::git::Failed;
    use prw_core::process::STOPPED;

    let read = sha("aaaa111");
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
        let info = LeaseFailure {
            words: prw_core::git::said(failed),
            unanswered: name != "http403" && name != "http404" && name != "http404_timed_out",
        };
        let result = LeaseRule::classify_push(Some(&info), Some(&read), None, &read);
        assert_eq!(result.is_err(), is_err, "{name}: {result:?}");
    }
}
