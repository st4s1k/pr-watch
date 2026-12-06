use super::*;
use crate::store;
use crate::wire::Failure;
use std::path::Path;

#[test]
fn valid_repo_slugs_parse_and_split() {
    for (raw, owner, name) in [
        ("acme/orders", "acme", "orders"),
        ("acme/.github", "acme", ".github"),
    ] {
        let slug: RepoSlug = raw.parse().unwrap();
        assert_eq!(slug.as_str(), raw);
        assert_eq!(slug.to_string(), raw);
        assert_eq!(slug.owner(), owner);
        assert_eq!(slug.name(), name);
        assert_eq!(slug.short_name(), name.parse::<RepoName>().unwrap());
    }
}

#[test]
fn invalid_repo_slugs_are_rejected() {
    for bad in [
        "",
        "orders",
        "host/acme/orders",
        "/orders",
        "acme/",
        "acme/..",
        "acme/a b",
        "../orders",
    ] {
        let err = bad.parse::<RepoSlug>().unwrap_err();
        assert_eq!(Failure::from(err).code, 1);
    }
}

#[test]
fn repo_slug_roundtrips_json_and_sqlite() {
    let slug: RepoSlug = "acme/orders".parse().unwrap();
    let json = serde_json::to_string(&slug).unwrap();
    assert_eq!(json, "\"acme/orders\"");
    assert_eq!(serde_json::from_str::<RepoSlug>(&json).unwrap(), slug);
    assert!(serde_json::from_str::<RepoSlug>("\"orders\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (k TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (k) VALUES (?1)", [&slug])
        .unwrap();
    let got: RepoSlug = conn.query_row("SELECT k FROM t", [], |r| r.get(0)).unwrap();
    assert_eq!(got, slug);
}
