use std::path::Path;

use prw_core::prreads::MockPrReads;
use prw_core::GithubError;
use prw_store::claimed::Claims;
use prw_store::store::{self, Connection};
use prw_types::clock;
use serde_json::{json, Value};

use super::HistoryLink;
use crate::prlinks::{Link, PrLinks};

const START: i64 = 1_763_300_000;
const CHECK: i64 = 300;

fn found(searched_at: i64) -> Value {
    json!({
        "at": {"github.com": clock::stamp(searched_at)},
        "prs": [{
            "key": "acme/harbor#214",
            "host": "github.com",
            "title": "Add retry",
            "state": "merged",
            "day": "2026-11-16T10:00:00Z",
            "url": "https://github.com/acme/harbor/pull/214",
        }]
    })
}

fn link_at(conn: &Connection, reads: &MockPrReads, round: i64, searched_at: i64) {
    HistoryLink { conn, reads, round }
        .run(&found(searched_at))
        .unwrap();
}

fn failing(times: usize) -> MockPrReads {
    let mut reads = MockPrReads::new();
    reads
        .expect_pr_fields()
        .times(times)
        .returning(|_, _, _| Err(GithubError::Gh("no access".into())));
    reads
}

#[test]
fn the_branch_is_read_once_per_pr() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let sprint =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});
    Claims(&conn)
        .keep_read(&json!({
            "rows": [{
                "key": "KIT-143",
                "subtask": true,
                "parent": {"key": "KIT-140", "title": "Export job retries"},
                "sprint": sprint,
            }]
        }))
        .unwrap();
    let mut reads = MockPrReads::new();
    reads
        .expect_pr_fields()
        .times(1)
        .returning(|_, _, _| Ok(json!({"headRefName": "feat/KIT-143-retry"})));

    link_at(&conn, &reads, START, START);
    link_at(&conn, &reads, START + CHECK, START + CHECK);

    assert_eq!(
        PrLinks(&conn).get("acme/harbor#214").unwrap(),
        Some(Link {
            pr: "acme/harbor#214".into(),
            ticket: "KIT-143".into(),
            story: "KIT-140".into(),
            sprint: sprint.to_string(),
        })
    );
}

#[test]
fn a_failed_read_writes_no_line_and_the_next_check_reads_again() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let mut reads = failing(1);
    reads
        .expect_pr_fields()
        .times(1)
        .returning(|_, _, _| Ok(json!({"headRefName": "main"})));

    link_at(&conn, &reads, START, START);
    assert_eq!(PrLinks(&conn).get("acme/harbor#214").unwrap(), None);

    link_at(&conn, &reads, START + CHECK, START + CHECK);
    assert!(PrLinks(&conn).get("acme/harbor#214").unwrap().is_some());
}

#[test]
fn a_pr_that_keeps_failing_stops_being_read() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let reads = failing(3);

    for check in 0..5 {
        let round = START + check * CHECK;
        link_at(&conn, &reads, round, round);
        link_at(&conn, &reads, round, round);
    }
}

#[test]
fn a_failure_while_the_search_gets_no_answer_is_not_counted() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let reads = failing(5);

    for check in 1..=5 {
        link_at(&conn, &reads, START + check * CHECK, START);
    }
}
