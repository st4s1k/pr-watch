use prw_types::clock;
use serde_json::Value;

use super::Cover;
use crate::github::{GithubIssue, GithubKind};
use crate::pageheader::PageHeader;
use crate::teammate::RepoState;

fn now() -> i64 {
    clock::parse("2026-11-02T11:19:00Z").unwrap()
}

fn issue(kind: GithubKind, hosts: &[&str]) -> GithubIssue {
    GithubIssue {
        kind,
        hosts: hosts.iter().map(|host| (*host).to_string()).collect(),
        ..GithubIssue::default()
    }
}

fn repo(name: &str, error: Option<&str>) -> RepoState {
    RepoState {
        name: name.into(),
        error: error.map(str::to_string),
        ..RepoState::default()
    }
}

fn slow_repo(name: &str, slow: bool, as_of: i64) -> RepoState {
    RepoState {
        name: name.into(),
        slow,
        as_of: Some(as_of),
        ..RepoState::default()
    }
}

fn cover_of(header: &PageHeader, repos: &[RepoState]) -> Option<Value> {
    Cover::of(header, repos, now())
}

#[test]
fn every_repo_failing_offline_says_cant_reach_with_retry() {
    let as_of = "2026-11-02T11:15:00Z";
    let at = clock::parse(as_of).unwrap();
    let mut header = PageHeader::calm();
    header.github = Some(GithubIssue {
        as_of: Some(at),
        ..issue(GithubKind::Offline, &["github.com"])
    });
    let repos = [
        repo("orders", Some("dial tcp: no such host")),
        repo("web", Some("dial tcp: no such host")),
    ];
    let cover = cover_of(&header, &repos).expect("offline cover");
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
    let mut header = PageHeader::calm();
    header.github = Some(issue(GithubKind::Offline, &["github.com"]));
    let repos = [
        repo("orders", None),
        repo("web", Some("dial tcp: no such host")),
    ];
    assert!(cover_of(&header, &repos).is_none());
}

#[test]
fn a_running_check_spins_and_says_checking_again() {
    let mut header = PageHeader::calm();
    header.github = Some(issue(GithubKind::Offline, &["github.com"]));
    header.watcher.checking = true;
    let repos = [repo("orders", Some("dial tcp: no such host"))];
    let cover = cover_of(&header, &repos).expect("checking cover");
    assert_eq!(cover["line"], "Can't reach github.com · VPN or network?");
    assert_eq!(cover["sub"], "checking again now · no cards read yet");
    assert_eq!(cover["spin"], true);
    assert_eq!(cover["retry"], false);
}

#[test]
fn auth_says_gh_is_not_logged_in() {
    let mut header = PageHeader::calm();
    header.github = Some(issue(GithubKind::Auth, &["github.example"]));
    header.watcher.manual = true;
    let repos = [repo("orders", Some("401 bad credentials"))];
    let cover = cover_of(&header, &repos).expect("auth cover");
    assert_eq!(cover["line"], "GitHub is not signed in for github.example");
    assert_eq!(cover["sub"], "press Check now · no cards read yet");
    assert_eq!(cover["retry"], true);
    assert_eq!(cover["spin"], false);
}

#[test]
fn an_older_read_includes_its_day_via_clock_when() {
    let as_of = "2026-11-01T11:15:00Z";
    let at = clock::parse(as_of).unwrap();
    let mut header = PageHeader::calm();
    header.github = Some(GithubIssue {
        as_of: Some(at),
        ..issue(GithubKind::Offline, &["github.com"])
    });
    let repos = [repo("orders", Some("dial tcp: no such host"))];
    let cover = cover_of(&header, &repos).expect("offline cover");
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
    let header = PageHeader::calm();
    let one_slow = [
        slow_repo("orders", true, at),
        slow_repo("web", false, at),
        slow_repo("api", false, at),
    ];
    assert!(cover_of(&header, &one_slow).is_none());

    let all_slow_first_miss = [
        slow_repo("orders", true, at),
        slow_repo("web", true, at),
        slow_repo("api", true, at),
    ];
    let cover = cover_of(&header, &all_slow_first_miss).expect("slow cover");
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

    let mut header = PageHeader::calm();
    header.github = Some(GithubIssue {
        until: Some(until_at),
        ..issue(GithubKind::Rate, &["github.com"])
    });
    let rate = [repo(
        "orders",
        Some("GitHub's rate limit is used up until 2026-11-02T11:41:00Z"),
    )];
    assert_eq!(
        cover_of(&header, &rate).unwrap()["line"],
        format!("GitHub's rate limit used up · goes on at {expected}")
    );

    let mut header = PageHeader::calm();
    header.github = Some(issue(GithubKind::Rate, &["github.com"]));
    let rate_no_time = [repo("orders", Some("API rate limit exceeded"))];
    assert_eq!(
        cover_of(&header, &rate_no_time).unwrap()["line"],
        "GitHub's rate limit used up · goes on once it resets"
    );

    let mut header = PageHeader::calm();
    header.github = Some(GithubIssue {
        until: Some(until_at),
        ..issue(GithubKind::Pause, &["github.com"])
    });
    let pause = [repo(
        "orders",
        Some("GitHub asks for a pause until 2026-11-02T11:41:00Z"),
    )];
    let pause_line = cover_of(&header, &pause).unwrap()["line"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        pause_line,
        format!("GitHub asks for a pause · goes on at {expected}")
    );
    assert!(!pause_line.contains("used up"));
}
