use serde_json::{json, Value};

use crate::mineitems::{Item, MineItems};
use crate::mineopens::settled_body;

const KINDS: [(&str, &str, &str); 3] = [
    ("finding", "Finding", "Findings"),
    ("comment", "Comment", "Comments"),
    (
        "change",
        "Change handed to the session",
        "Changes handed to the session",
    ),
];

pub(crate) struct SettledFold;

impl SettledFold {
    pub(crate) fn json(pr: &Value, now: i64) -> Value {
        let items = MineItems::of(pr).settled();
        if items.is_empty() {
            return Value::Null;
        }
        let row = |item: &Item| {
            json!({
                "id": item.id, "kind": item.kind, "mark": "ok", "title": item.title,
                "who": item.who, "words": item.words, "call": item.call, "body": true,
                "part": format!("settled {}", item.id),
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
