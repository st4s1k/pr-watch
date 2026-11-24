use serde_json::{json, Value};

use crate::mineitems::{Item, MineItems};
use crate::mineopens::settled_body;

/// A settled kind and its heading, for one and for many.
const KINDS: [(&str, &str, &str); 3] = [
    ("finding", "Finding", "Findings"),
    ("comment", "Comment", "Comments"),
    (
        "change",
        "Change handed to the session",
        "Changes handed to the session",
    ),
];

/// The Settled fold of an opened My PRs card.
pub(crate) struct SettledFold;

impl SettledFold {
    pub(crate) fn json(pr: &Value, now: i64) -> Value {
        let items = MineItems::of(pr).settled();
        if items.is_empty() {
            return Value::Null;
        }
        let row = |item: &Item| {
            let part = format!("settled {}", item.id);
            json!({
                "id": item.id, "kind": item.kind, "ref": item.reference, "mark": "ok", "glyph": "", "title": item.title,
                "who": item.who, "words": item.words, "link": Value::Null, "fresh": item.fresh,
                "existing": item.existing, "call": item.call, "tip": "", "body": true,
                "part": part, "owner": Value::Null, "word": item.word,
                "opens": settled_body(pr, now, &item.kind, &item.id),
            })
        };
        let sections: Vec<Value> = KINDS
            .iter()
            .filter_map(|(kind, one, many)| {
                let of_kind: Vec<&Item> = items.iter().filter(|item| item.kind == *kind).collect();
                let heading = if of_kind.len() == 1 { one } else { many };
                let rows: Vec<Value> = of_kind.into_iter().map(row).collect();
                (!rows.is_empty()).then(|| json!({"heading": heading, "rows": rows}))
            })
            .collect();
        json!({"summary": "Settled", "count": items.len(), "sections": sections})
    }
}
