use super::*;
use crate::store;
use std::path::Path;

fn session(conn: &store::Connection, kind: &str, key: &str, pr: &str, began: i64) {
    conn.execute(
        &format!(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('{kind}-{key}-{pr}-{began}', '{kind}', '{key}', '{pr}', 'j', 'h', '', 1, 'ended', {began})"
        ),
        [],
    )
    .unwrap();
}

#[test]
fn session_began_needs_a_row_since_the_card_entered() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    assert!(!keep.session_began("fix", "T-1", "o#1", 100).unwrap());
    session(&conn, "fix", "T-1", "o#1", 99);
    assert!(!keep.session_began("fix", "T-1", "o#1", 100).unwrap());
    session(&conn, "fix", "T-1", "o#2", 100);
    assert!(!keep.session_began("fix", "T-1", "o#1", 100).unwrap());
    session(&conn, "fix", "T-1", "o#1", 100);
    assert!(keep.session_began("fix", "T-1", "o#1", 100).unwrap());
}

#[test]
fn session_began_for_a_build_matches_the_ticket_since_the_card_entered() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    session(&conn, "build", "T-1", "", 1);
    assert!(!keep.session_began("build", "T-1", "o#1", 100).unwrap());
    session(&conn, "build", "T-1", "", 100);
    assert!(keep.session_began("build", "T-1", "o#1", 100).unwrap());
    assert!(!keep.session_began("build", "T-2", "o#1", 100).unwrap());
    assert!(!keep.session_began("build", "", "o#1", 100).unwrap());
}
