use prw_pr::engine::PRIVATE;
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
        ]
    );
    assert_eq!(
        TicketPrintRule::mark_decision("orders#301", "ORD-5 edited", true).changes,
        Vec::new()
    );
}
