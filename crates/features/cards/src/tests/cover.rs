use prw_types::clock;
use serde_json::json;

use super::Cover;

fn now() -> i64 {
    clock::parse("2026-11-02T11:19:00Z").unwrap()
}

#[test]
fn every_repo_failing_offline_says_cant_reach_with_retry() {
    let as_of = "2026-11-02T11:15:00Z";
    let at = clock::parse(as_of).unwrap();
    let answer = json!({
        "loading": false,
        "repos": [
            {"name": "orders", "error": "dial tcp: no such host"},
            {"name": "web", "error": "dial tcp: no such host"},
        ],
        "github": {"kind": "offline", "hosts": ["github.com"], "asOf": as_of},
        "watcher": {"checking": false, "interval": 60},
    });
    let cover = Cover::of(&answer, now()).expect("offline cover");
    assert_eq!(cover["line"], "Can't reach github.com · VPN or network?");
    assert_eq!(
        cover["sub"],
        format!(
            "checked again at the next check · last read {} (4 min)",
            clock::local_time(at)
        )
    );
    assert_eq!(cover["retry"], true);
    assert_eq!(cover["spin"], false);
}

#[test]
fn one_repo_read_gives_no_cover() {
    let answer = json!({
        "loading": false,
        "repos": [
            {"name": "orders", "error": null},
            {"name": "web", "error": "dial tcp: no such host"},
        ],
        "github": {"kind": "offline", "hosts": ["github.com"]},
        "watcher": {"checking": false, "interval": 60},
    });
    assert!(Cover::of(&answer, now()).is_none());
}

#[test]
fn a_running_check_spins_and_says_checking_again() {
    let answer = json!({
        "loading": false,
        "repos": [{"name": "orders", "error": "dial tcp: no such host"}],
        "github": {"kind": "offline", "hosts": ["github.com"]},
        "watcher": {"checking": true, "interval": 60},
    });
    let cover = Cover::of(&answer, now()).expect("checking cover");
    assert_eq!(cover["line"], "Can't reach github.com · VPN or network?");
    assert_eq!(cover["sub"], "checking again now · no cards read yet");
    assert_eq!(cover["spin"], true);
    assert_eq!(cover["retry"], false);
}

#[test]
fn auth_says_gh_is_not_logged_in() {
    let answer = json!({
        "loading": false,
        "repos": [{"name": "orders", "error": "401 bad credentials"}],
        "github": {"kind": "auth", "hosts": ["github.example"]},
        "watcher": {"checking": false, "interval": 0},
    });
    let cover = Cover::of(&answer, now()).expect("auth cover");
    assert_eq!(cover["line"], "GitHub is not signed in for github.example");
    assert_eq!(cover["sub"], "press Check now · no cards read yet");
    assert_eq!(cover["retry"], true);
    assert_eq!(cover["spin"], false);
}

#[test]
fn an_older_read_includes_its_day_via_clock_when() {
    let as_of = "2026-11-01T11:15:00Z";
    let at = clock::parse(as_of).unwrap();
    let answer = json!({
        "loading": false,
        "repos": [{"name": "orders", "error": "dial tcp: no such host"}],
        "github": {"kind": "offline", "hosts": ["github.com"], "asOf": as_of},
        "watcher": {"checking": false, "interval": 60},
    });
    let cover = Cover::of(&answer, now()).expect("offline cover");
    let expected_when = clock::when(at, now());
    assert_ne!(
        expected_when,
        clock::local_time(at),
        "yesterday's read must include its day, not a bare HH:MM"
    );
    assert_eq!(
        cover["sub"],
        format!("checked again at the next check · last read {expected_when} (1 d)")
    );
}
