use crate::foldopens::{FoldOpens, MarkChoice};
use crate::mineparts::FoldRow;
use serde_json::json;

#[test]
fn fold_opens_round_trips_production_variants_identically() {
    let raw = json!({
        "id": "f1",
        "kind": "finding",
        "mark": "crit",
        "severity": "critical",
        "title": "Bug",
        "who": "You",
        "words": "",
        "call": true,
        "body": true,
        "part": "row f1",
        "owner": {
            "kind": "you",
            "name": "You",
            "said": "You",
            "title": "",
            "again": null,
            "start": false,
            "holds": ""
        },
        "opens": {
            "asked": [],
            "dom": "finding-api-1-f1",
            "fix": null,
            "id": "f1",
            "kind": "finding",
            "mark": {
                "choices": "[{\"label\":\"Open\",\"value\":\"\"},{\"label\":\"Done\",\"value\":\"done\"}]",
                "label": "Open",
                "value": ""
            },
            "owner": null,
            "place": {"text": "src/a.rs:1", "title": "src/a.rs, line 1", "url": ""},
            "problem": "Nil deref",
            "send": true,
            "settle": null,
            "side": "fside-api-1-f1",
            "thread": {
                "earlier": "1 earlier reply",
                "newest": [{"at": "11:05", "key": "api#1 you", "parts": [{"kind": "text", "pieces": [{"kind": "text", "text": "Fixed"}]}], "who": "you"}],
                "older": [{"at": "10:00", "key": "api#1 bo", "parts": [{"kind": "code", "text": "x()"}], "who": "bo"}],
                "wait": null
            },
            "why": ""
        }
    });
    let row: FoldRow = serde_json::from_value(raw.clone()).unwrap();
    let encoded = serde_json::to_value(&row).unwrap();
    assert_eq!(encoded, raw);
    assert!(matches!(row.opens, Some(FoldOpens::Finding(_))));
    assert_eq!(
        MarkChoice {
            value: String::new(),
            label: "Open".into()
        }
        .label,
        "Open"
    );
}

#[test]
fn fold_opens_handles_legacy_zero_older_and_ended_parts() {
    let opens: FoldOpens = serde_json::from_value(json!({
        "kind": "ended",
        "parts": [
            {"kind": "session", "id": "s1", "name": "s1", "endedAt": "12:00"},
            {
                "kind": "comment",
                "id": "c1",
                "thread": {"older": 0, "newest": []},
                "place": {"text": "a.rs", "url": ""}
            }
        ]
    }))
    .unwrap();
    let FoldOpens::Ended { parts } = opens else {
        panic!("expected Ended");
    };
    assert_eq!(parts.len(), 2);
}
