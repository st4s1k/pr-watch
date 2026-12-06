use super::*;
use crate::store;
use crate::wire::Failure;
use std::path::Path;

#[test]
fn valid_conversation_ids_parse_and_display() {
    for raw in ["550e8400-e29b-41d4-a716-446655440000", "conv-abc"] {
        let id: ConversationId = raw.parse().unwrap();
        assert_eq!(id.as_str(), raw);
        assert_eq!(id.to_string(), raw);
    }
}

#[test]
fn invalid_conversation_ids_are_rejected() {
    for raw in ["", "a b", "a/b", "a\\b", "../x", "a..b", "a\nb"] {
        let bad = raw.parse::<ConversationId>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{raw} is not a conversation id"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}

#[test]
fn conversation_id_roundtrips_json_and_sqlite() {
    let id: ConversationId = "conv-abc".parse().unwrap();
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, "\"conv-abc\"");
    assert_eq!(serde_json::from_str::<ConversationId>(&json).unwrap(), id);
    assert!(serde_json::from_str::<ConversationId>("\"a/b\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (id TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (id) VALUES (?1)", [&id])
        .unwrap();
    let got: ConversationId = conn
        .query_row("SELECT id FROM t", [], |r| r.get(0))
        .unwrap();
    assert_eq!(got, id);
}
