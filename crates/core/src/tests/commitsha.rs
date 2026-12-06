use super::*;
use crate::store;
use crate::wire::Failure;
use std::path::Path;

#[test]
fn valid_commit_shas_parse_and_shorten_to_seven() {
    let full = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
    let sha: CommitSha = full.parse().unwrap();
    assert_eq!(sha.as_str(), full);
    assert_eq!(sha.to_string(), full);
    assert_eq!(sha.short().as_str(), "a1b2c3d");

    let seven: CommitSha = "ABCDEF0".parse().unwrap();
    assert_eq!(seven.short(), seven);
}

#[test]
fn invalid_commit_shas_are_rejected() {
    for raw in [
        "",
        "abc",
        "123456",
        "123456g",
        "h301111",
        "a1b2c3d4e5f60718293a4b5c6d7e8f90123456789",
        "a1b2c3d ",
    ] {
        let bad = raw.parse::<CommitSha>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{raw} is not a commit SHA"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}

#[test]
fn commit_sha_roundtrips_json_and_sqlite() {
    let sha: CommitSha = "0123456789abcdef".parse().unwrap();
    let json = serde_json::to_string(&sha).unwrap();
    assert_eq!(json, "\"0123456789abcdef\"");
    assert_eq!(serde_json::from_str::<CommitSha>(&json).unwrap(), sha);
    assert!(serde_json::from_str::<CommitSha>("\"bad\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (sha TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (sha) VALUES (?1)", [&sha])
        .unwrap();
    let got: CommitSha = conn
        .query_row("SELECT sha FROM t", [], |r| r.get(0))
        .unwrap();
    assert_eq!(got, sha);
}
