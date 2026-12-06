use super::*;
use crate::store;
use crate::wire::Failure;
use std::path::Path;

#[test]
fn valid_account_ids_parse_and_display() {
    for raw in ["557058:abc-123_def", "me-1"] {
        let id: AccountId = raw.parse().unwrap();
        assert_eq!(id.as_str(), raw);
        assert_eq!(id.to_string(), raw);
    }
}

#[test]
fn invalid_account_ids_are_rejected() {
    for raw in ["", "a b", "a/b", "a\\b", "../x", "a@b", "a\nb"] {
        let bad = raw.parse::<AccountId>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{raw} is not an account id"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}

#[test]
fn account_id_roundtrips_json_and_sqlite() {
    let id: AccountId = "557058:abc-123_def".parse().unwrap();
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, "\"557058:abc-123_def\"");
    assert_eq!(serde_json::from_str::<AccountId>(&json).unwrap(), id);
    assert!(serde_json::from_str::<AccountId>("\"a/b\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (id TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (id) VALUES (?1)", [&id])
        .unwrap();
    let got: AccountId = conn
        .query_row("SELECT id FROM t", [], |r| r.get(0))
        .unwrap();
    assert_eq!(got, id);
}
