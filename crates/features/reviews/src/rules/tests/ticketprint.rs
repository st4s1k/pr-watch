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
                kind: "privreviewed",
                key: "orders#301".into(),
            },
            Change::Clear {
                kind: "privreviewed-on",
                key: "orders#301".into(),
            },
        ]
    );
    assert_eq!(
        TicketPrintRule::mark_decision("orders#301", "ORD-5 edited", true).changes,
        Vec::new()
    );
}

fn due(key: &str, tickets: &[(&str, Option<&str>)]) -> DuePr {
    DuePr {
        key: key.into(),
        read: tickets
            .iter()
            .map(|(ticket, _)| ((*ticket).into(), json!({})))
            .collect(),
        compared: tickets
            .iter()
            .filter_map(|(ticket, stamp)| Some((ticket.parse().unwrap(), (*stamp)?.into())))
            .collect(),
    }
}

fn tickets(keys: &[&str]) -> BTreeSet<TicketKey> {
    keys.iter().map(|key| key.parse().unwrap()).collect()
}

const TEN: &str = "2026-12-19T10:00:00Z";
const ELEVEN: &str = "2026-12-19T11:00:00Z";

#[test]
fn tickets_to_read_skips_only_tickets_compared_at_todays_stamp() {
    let one_moved = [due(
        "orders#1",
        &[
            ("ACME-1", Some(TEN)),
            ("ACME-2", Some(TEN)),
            ("ACME-3", None),
        ],
    )];
    assert_eq!(
        TicketPrintRule::tickets_to_read(&one_moved, None),
        TicketsToRead {
            tickets: tickets(&["ACME-1", "ACME-2", "ACME-3"]),
            stamps: Vec::new(),
        }
    );

    let updated = HashMap::from([
        ("ACME-1".into(), TEN.into()),
        ("ACME-2".into(), ELEVEN.into()),
    ]);
    assert_eq!(
        TicketPrintRule::tickets_to_read(&one_moved, Some(&updated)),
        TicketsToRead {
            tickets: tickets(&["ACME-2", "ACME-3"]),
            stamps: vec![ComparedStamp {
                pr: "orders#1".into(),
                ticket: "ACME-2".parse().unwrap(),
                stamp: ELEVEN.into(),
            }],
        }
    );

    let none_moved = [due(
        "orders#1",
        &[("ACME-1", Some(TEN)), ("ACME-2", Some(ELEVEN))],
    )];
    assert_eq!(
        TicketPrintRule::tickets_to_read(&none_moved, Some(&updated)),
        TicketsToRead::default()
    );
}

#[test]
fn tickets_to_read_holds_a_ticket_one_pr_was_compared_with_and_another_was_not() {
    let prs = [
        due("orders#1", &[("ACME-1", Some(ELEVEN))]),
        due("orders#2", &[("ACME-1", Some(TEN))]),
    ];
    let updated = HashMap::from([("ACME-1".into(), ELEVEN.into())]);
    assert_eq!(
        TicketPrintRule::tickets_to_read(&prs, Some(&updated)),
        TicketsToRead {
            tickets: tickets(&["ACME-1"]),
            stamps: vec![ComparedStamp {
                pr: "orders#2".into(),
                ticket: "ACME-1".parse().unwrap(),
                stamp: ELEVEN.into(),
            }],
        }
    );
}
