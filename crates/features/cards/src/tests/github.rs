use std::path::Path;

use prw_core::process::STOPPED;
use prw_store::keep::{self, ReadFailing};
use prw_store::store;

use super::Failing;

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
            "rate_limit",
            "API rate limit exceeded (HTTP 403)",
            false,
            "rate",
        ),
        (
            "own_limit",
            "reading orders took over 4 min: stopped, tried again at the next check",
            false,
            "error",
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
