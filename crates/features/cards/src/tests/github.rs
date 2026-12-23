use std::path::Path;

use prw_core::process::STOPPED;
use prw_store::keep::{self, ReadFailing};
use prw_store::store;

use super::{block, Failing, GithubKind};
use crate::teammate::RepoState;
use prw_types::clock;

#[test]
fn failing_kind_uses_stored_network_flag_across_failure_table() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let cases = [
        ("timeout", "GitHub did not answer in time", true, "offline"),
        ("refused", "connection refused", true, "offline"),
        ("reset", "connection reset by peer", true, "offline"),
        ("dns", "no such host", true, "offline"),
        ("tls", "tls handshake failure", true, "offline"),
        ("proxy", "could not resolve proxy", true, "offline"),
        ("http401", "Bad credentials (HTTP 401)", false, "auth"),
        ("http403", "Forbidden (HTTP 403)", false, "error"),
        ("http404", "Not Found (HTTP 404)", false, "repo"),
        ("http429", "Too Many Requests (HTTP 429)", false, "error"),
        ("http502", "Bad Gateway (HTTP 502)", false, "down"),
        (
            "unfinished",
            "GitHub could not finish the query",
            false,
            "down",
        ),
        (
            "rate_limit",
            "API rate limit exceeded (HTTP 403)",
            false,
            "rate",
        ),
        (
            "own_limit",
            "reading orders took over 4 min: stopped, tried again at the next check",
            false,
            "slow",
        ),
        ("stopped", &format!("GitHub {STOPPED}"), false, "error"),
        ("http404_timed_out", "timed out (HTTP 404)", false, "repo"),
    ];
    for (repo, why, network, expected) in cases {
        keep::Keep::on(&conn)
            .put_read_failing(
                repo,
                &ReadFailing {
                    since: 1_800_000_000,
                    logged: 1_800_000_000,
                    network,
                    why: why.into(),
                },
            )
            .unwrap();
        let found = Failing::of(&conn, repo).expect(repo);
        assert_eq!(found.kind, expected, "{repo}");
    }
}

#[test]
fn failing_of_old_row_without_kind_falls_back_to_stored_text() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = keep::Keep::on(&conn);
    keep.note_put(
        keep::READ_FAILING,
        "offline-old",
        "1800000000|1800000000|dial tcp: no such host",
    )
    .unwrap();
    keep.note_put(
        keep::READ_FAILING,
        "repo-old",
        "1800000000|1800000000|HTTP 404: Not Found",
    )
    .unwrap();
    keep.note_put(
        keep::READ_FAILING,
        "stopped-old",
        &format!("1800000000|1800000000|gh {STOPPED}"),
    )
    .unwrap();
    assert_eq!(Failing::of(&conn, "offline-old").unwrap().kind, "offline");
    assert_eq!(Failing::of(&conn, "repo-old").unwrap().kind, "repo");
    assert_eq!(Failing::of(&conn, "stopped-old").unwrap().kind, "error");
}

#[test]
fn failing_and_block_recognize_pause_kind_and_latest_until_stamp() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    keep::Keep::on(&conn)
        .put_read_failing(
            "orders",
            &ReadFailing {
                since: 1_800_000_000,
                logged: 1_800_000_000,
                network: false,
                why: "GitHub asks for a pause until 2026-12-17T14:41:00Z".into(),
            },
        )
        .unwrap();
    assert_eq!(Failing::of(&conn, "orders").unwrap().kind, "pause");

    let repos = vec![
        RepoState {
            name: "orders".into(),
            host: "github.com".into(),
            error: Some("GitHub's rate limit is used up until 2026-12-17T14:41:00Z".into()),
            error_kind: Some(GithubKind::Rate),
            as_of: clock::parse("2026-12-17T14:02:00Z"),
            ..RepoState::default()
        },
        RepoState {
            name: "web".into(),
            host: "github.com".into(),
            error: Some("GitHub's rate limit is used up until 2026-12-17T14:45:00Z".into()),
            error_kind: Some(GithubKind::Rate),
            as_of: clock::parse("2026-12-17T14:03:00Z"),
            ..RepoState::default()
        },
    ];
    let got = block(&repos, &[None, None], None, 1_800_000_000).unwrap();
    assert_eq!(got.kind, super::GithubKind::Rate);
    assert_eq!(
        got.until.map(prw_types::clock::stamp).as_deref(),
        Some("2026-12-17T14:45:00Z")
    );

    let no_stamp = vec![RepoState {
        name: "orders".into(),
        host: "github.com".into(),
        error: Some("API rate limit exceeded (HTTP 403)".into()),
        error_kind: Some(GithubKind::Rate),
        ..RepoState::default()
    }];
    assert!(block(&no_stamp, &[None], None, 1_800_000_000)
        .unwrap()
        .until
        .is_none());
}

#[test]
fn an_outage_of_minutes_that_ends_on_a_network_text_shows_offline_since_its_start() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let now = 1_800_000_000;
    let started = now - 5 * 60;
    keep::Keep::on(&conn)
        .put_read_failing(
            "orders",
            &ReadFailing {
                since: started,
                logged: started,
                network: true,
                why: "could not reach github.com".into(),
            },
        )
        .unwrap();
    let failing = Failing::of(&conn, "orders").unwrap();
    let repos = [RepoState {
        name: "orders".into(),
        host: "github.com".into(),
        error: Some(failing.why),
        error_kind: Some(GithubKind::of(failing.kind)),
        ..RepoState::default()
    }];

    let got = block(&repos, &[Some(failing.since)], None, now).unwrap();

    assert_eq!(got.kind, super::GithubKind::Offline);
    assert_eq!(got.since, Some(started));
}
