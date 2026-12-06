use super::*;
use crate::store;
use crate::wire::Failure;
use std::path::Path;

#[test]
fn valid_repo_names_parse_and_print() {
    for raw in ["orders", "acme-orders", ".github", "a.b_c"] {
        let name: RepoName = raw.parse().unwrap();
        assert_eq!(name.as_str(), raw);
        assert_eq!(name.to_string(), raw);
    }
}

#[test]
fn invalid_repo_names_are_rejected() {
    for bad in [
        "",
        ".",
        "..",
        "a..b",
        "acme/orders",
        "orders#1",
        "a@b",
        "a\\b",
        "a b",
    ] {
        let err = bad.parse::<RepoName>().unwrap_err();
        assert_eq!(Failure::from(err).code, 1);
    }
}

#[test]
fn repo_name_roundtrips_json_and_sqlite() {
    let name: RepoName = "orders".parse().unwrap();
    let json = serde_json::to_string(&name).unwrap();
    assert_eq!(json, "\"orders\"");
    assert_eq!(serde_json::from_str::<RepoName>(&json).unwrap(), name);
    assert!(serde_json::from_str::<RepoName>("\"acme/orders\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (k TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (k) VALUES (?1)", [&name])
        .unwrap();
    let got: RepoName = conn.query_row("SELECT k FROM t", [], |r| r.get(0)).unwrap();
    assert_eq!(got, name);
}
