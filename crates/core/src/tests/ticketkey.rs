use super::*;
use crate::optid::OptionId;
use crate::store;
use crate::wire::Failure;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[test]
fn valid_ticket_keys_parse_and_print() {
    for raw in ["ABC-1", "S-2", "A1-2", "AB_C1-999"] {
        let key: TicketKey = raw.parse().unwrap();
        assert_eq!(key.as_str(), raw);
        assert_eq!(key.to_string(), raw);
    }
}

#[test]
fn invalid_ticket_keys_are_rejected() {
    for bad in [
        "",
        "abc-1",
        "ABC-",
        "ABC1",
        "1A-2",
        "-1",
        "ABC-1@repo",
        "orders#10",
        "ABC-1a",
        "ABC- 1",
    ] {
        let err = bad.parse::<TicketKey>().unwrap_err();
        assert_eq!(Failure::from(err).code, 1);
    }
}

#[test]
fn ticket_key_roundtrips_json_and_sqlite() {
    let key: TicketKey = "ABC-1".parse().unwrap();
    let json = serde_json::to_string(&key).unwrap();
    assert_eq!(json, "\"ABC-1\"");
    assert_eq!(serde_json::from_str::<TicketKey>(&json).unwrap(), key);
    assert!(serde_json::from_str::<TicketKey>("\"bad\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (k TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (k) VALUES (?1)", [&key])
        .unwrap();
    let got: TicketKey = conn.query_row("SELECT k FROM t", [], |r| r.get(0)).unwrap();
    assert_eq!(got, key);
}

#[test]
fn parse_unit_handles_plain_and_repo_units() {
    assert_eq!(
        TicketKey::parse_unit("ABC-1").unwrap(),
        ("ABC-1".parse().unwrap(), None)
    );
    assert_eq!(
        TicketKey::parse_unit("ABC-1@orders").unwrap(),
        ("ABC-1".parse().unwrap(), Some("orders".parse().unwrap()))
    );
    assert!(TicketKey::parse_unit("ABC-1@").is_err());
    assert!(TicketKey::parse_unit("ABC-1@a@b").is_err());
    assert!(TicketKey::parse_unit("bad@orders").is_err());
    assert!(TicketKey::parse_unit("orders#10").is_err());
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Holder {
    #[serde(default, with = "OptionId")]
    ticket: Option<TicketKey>,
}

#[test]
fn option_id_maps_empty_string_and_null_to_none() {
    let empty: Holder = serde_json::from_str(r#"{"ticket":""}"#).unwrap();
    assert_eq!(empty.ticket, None);
    assert_eq!(serde_json::to_string(&empty).unwrap(), r#"{"ticket":""}"#);

    let missing: Holder = serde_json::from_str("{}").unwrap();
    assert_eq!(missing.ticket, None);

    let present: Holder = serde_json::from_str(r#"{"ticket":"PRJ-7"}"#).unwrap();
    assert_eq!(present.ticket, Some("PRJ-7".parse().unwrap()));
    assert_eq!(
        serde_json::to_string(&present).unwrap(),
        r#"{"ticket":"PRJ-7"}"#
    );
}
