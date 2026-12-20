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
        "watcher": {"checking": false, "interval": 60, "manual": true},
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

#[test]
fn one_slow_repo_of_three_gives_no_cover_and_all_slow_says_github_is_slow() {
    let as_of = "2026-11-02T11:15:00Z";
    let at = clock::parse(as_of).unwrap();
    let one_slow = json!({
        "loading": false,
        "repos": [
            {"name": "orders", "error": null, "slow": true, "asOf": as_of},
            {"name": "web", "error": null, "slow": false, "asOf": as_of},
            {"name": "api", "error": null, "slow": false, "asOf": as_of},
        ],
        "github": null,
        "watcher": {"checking": false, "interval": 60},
    });
    assert!(Cover::of(&one_slow, now()).is_none());

    let all_slow_first_miss = json!({
        "loading": false,
        "repos": [
            {"name": "orders", "error": null, "slow": true, "asOf": as_of},
            {"name": "web", "error": null, "slow": true, "asOf": as_of},
            {"name": "api", "error": null, "slow": true, "asOf": as_of},
        ],
        "github": null,
        "watcher": {"checking": false, "interval": 60},
    });
    let cover = Cover::of(&all_slow_first_miss, now()).expect("slow cover");
    assert_eq!(cover["line"], "GitHub is slow");
    assert_eq!(
        cover["sub"],
        format!(
            "checked again at the next check · last read {} (4 min)",
            clock::local_time(at)
        )
    );
}

#[test]
fn rate_and_pause_covers_show_when_checks_go_on() {
    let until = "2026-11-02T11:41:00Z";
    let until_at = clock::parse(until).unwrap();
    let expected = clock::when(until_at, now());

    let rate = json!({
        "loading": false,
        "repos": [{"name": "orders", "error": "GitHub's rate limit is used up until 2026-11-02T11:41:00Z"}],
        "github": {"kind": "rate", "hosts": ["github.com"], "until": until},
        "watcher": {"checking": false, "interval": 60},
    });
    assert_eq!(
        Cover::of(&rate, now()).unwrap()["line"],
        format!("GitHub's rate limit used up · goes on at {expected}")
    );

    let rate_no_time = json!({
        "loading": false,
        "repos": [{"name": "orders", "error": "API rate limit exceeded"}],
        "github": {"kind": "rate", "hosts": ["github.com"]},
        "watcher": {"checking": false, "interval": 60},
    });
    assert_eq!(
        Cover::of(&rate_no_time, now()).unwrap()["line"],
        "GitHub's rate limit used up · goes on once it resets"
    );

    let pause = json!({
        "loading": false,
        "repos": [{"name": "orders", "error": "GitHub asks for a pause until 2026-11-02T11:41:00Z"}],
        "github": {"kind": "pause", "hosts": ["github.com"], "until": until},
        "watcher": {"checking": false, "interval": 60},
    });
    let pause_line = Cover::of(&pause, now()).unwrap()["line"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        pause_line,
        format!("GitHub asks for a pause · goes on at {expected}")
    );
    assert!(!pause_line.contains("used up"));
}
