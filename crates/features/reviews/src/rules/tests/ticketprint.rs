use prw_pr::engine::{PRIVATE, PRIVATE_ON};
use prw_store::decision::Change;
use serde_json::json;
use std::collections::BTreeMap;

use super::*;

#[test]
fn ticketprint_changes_and_mark_idempotency() {
    let was = BTreeMap::from([(
        "ORD-5".into(),
        json!({"text": "h1", "comments": "c1", "count": 0}),
    )]);
    let same = was.clone();
    assert_eq!(TicketPrintRule::changes(&was, &same), "");

    let edited = BTreeMap::from([(
        "ORD-5".into(),
        json!({"text": "h2", "comments": "c1", "count": 0}),
    )]);
    assert_eq!(TicketPrintRule::changes(&was, &edited), "ORD-5 edited");

    let new_c = BTreeMap::from([(
        "ORD-5".into(),
        json!({"text": "h1", "comments": "c2", "count": 1}),
    )]);
    assert_eq!(TicketPrintRule::changes(&was, &new_c), "ORD-5 new comment");

    let edited_c = BTreeMap::from([(
        "ORD-5".into(),
        json!({"text": "h1", "comments": "c2", "count": 0}),
    )]);
    assert_eq!(
        TicketPrintRule::changes(&was, &edited_c),
        "ORD-5 comment changed"
    );

    let dec = TicketPrintRule::mark_decision("orders#301", "ORD-5 edited", false);
    assert_eq!(
        dec.changes,
        vec![
            Change::NoteText {
                kind: CHANGED,
                key: "orders#301".into(),
                value: "ORD-5 edited".into(),
            },
            Change::Clear {
                kind: PRIVATE,
                key: "orders#301".into(),
            },
            Change::Clear {
                kind: PRIVATE_ON,
                key: "orders#301".into(),
            },
        ]
    );
    assert_eq!(
        TicketPrintRule::mark_decision("orders#301", "ORD-5 edited", true).changes,
        Vec::new()
    );
}

#[test]
fn keys_to_read_skips_only_keys_with_matching_updated_stamp() {
    let k1: TicketKey = "ACME-1".parse().unwrap();
    let k2: TicketKey = "ACME-2".parse().unwrap();
    let k3: TicketKey = "ACME-3".parse().unwrap();
    let keys = vec![k1.clone(), k2.clone(), k3.clone()];

    let (read, record) = TicketPrintRule::keys_to_read(&keys, None, &HashMap::new());
    assert_eq!(read, keys);
    assert_eq!(record, Vec::new());

    let updated = HashMap::from([
        ("ACME-1".into(), "2026-12-19T10:00:00Z".into()),
        ("ACME-2".into(), "2026-12-19T11:00:00Z".into()),
    ]);
    let kept = HashMap::from([
        ("ACME-1".into(), "2026-12-19T10:00:00Z".into()),
        ("ACME-2".into(), "2026-12-19T10:00:00Z".into()),
    ]);
    let (read, record) = TicketPrintRule::keys_to_read(&keys, Some(&updated), &kept);
    assert_eq!(read, vec![k2.clone(), k3]);
    assert_eq!(record, vec![(k2, "2026-12-19T11:00:00Z".into())]);

    let kept_all = HashMap::from([
        ("ACME-1".into(), "2026-12-19T10:00:00Z".into()),
        ("ACME-2".into(), "2026-12-19T11:00:00Z".into()),
    ]);
    let (read, record) =
        TicketPrintRule::keys_to_read(&[k1, "ACME-2".parse().unwrap()], Some(&updated), &kept_all);
    assert_eq!(read, Vec::new());
    assert_eq!(record, Vec::new());
}
