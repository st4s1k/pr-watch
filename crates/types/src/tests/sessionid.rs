use super::*;
use crate::failure::Failure;

#[test]
fn valid_session_ids_parse_display_and_suffix() {
    for raw in ["orders-12-review", "PRJ-1-plan"] {
        let id: SessionId = raw.parse().unwrap();
        assert_eq!(id.as_str(), raw);
        assert_eq!(id.to_string(), raw);
    }
    let id: SessionId = "orders-12-review".parse().unwrap();
    assert_eq!(id.suffixed(2).as_str(), "orders-12-review-2");
}

#[test]
fn a_repo_in_a_session_name_is_lower_case_with_dashes() {
    assert_eq!(SessionId::repo_part("Orders.Api"), "orders-api");
    assert_eq!(SessionId::repo_part("A b:c#d"), "a-b-c-d");
    assert_eq!(SessionId::part("SHOP-12"), "SHOP-12");
}

#[test]
fn invalid_session_ids_are_rejected() {
    for raw in ["", "a b", "a/b", "a\\b", "../x", "a..b", "a\nb"] {
        let bad = raw.parse::<SessionId>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{raw} is not a session id"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}

#[test]
fn session_id_roundtrips_json_and_sqlite() {
    let id: SessionId = "orders-12-review".parse().unwrap();
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, "\"orders-12-review\"");
    assert_eq!(serde_json::from_str::<SessionId>(&json).unwrap(), id);
    assert!(serde_json::from_str::<SessionId>("\"a/b\"").is_err());

    let conn = rusqlite::Connection::open_in_memory().unwrap();
    let got: SessionId = conn.query_row("SELECT ?1", [&id], |r| r.get(0)).unwrap();
    assert_eq!(got, id);
}
