//! The Settled fold of an opened My PRs card's Review row: every finding, teammate's comment and handed change that is
//! settled, under a heading per kind, each row with the word that settled it and what it opens to (`mineopens`). The
//! fold is kept as `settled` and each row as `settled <id>`, all closed until pressed; a row that waits for your call
//! starts open. The template (`mine_review.html`, rows from `mine_rows.html`) writes it out, as the page's `mineGroups`
//! did.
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
    /// The Settled fold of one entry of `myPrs` at `now`, null with nothing settled. `key` is the card's, "orders#12";
    /// `kept` gives what you left kept by its key ("orders#12 settled").
    pub(crate) fn json(
        pr: &Value,
        key: &str,
        now: i64,
        kept: &dyn Fn(&str) -> Option<Value>,
    ) -> Value {
        let items = MineItems::of(pr).settled();
        if items.is_empty() {
            return Value::Null;
        }
        let held = |part: &str, start: bool| {
            kept(&format!("{key} {part}")).map_or(start, |said| crate::mineentry::truthy(&said))
        };
        let row = |item: &Item| {
            let part = format!("settled {}", item.id);
            json!({
                "id": item.id, "kind": item.kind, "ref": item.reference, "mark": "ok", "glyph": "", "title": item.title,
                "who": item.who, "words": item.words, "link": Value::Null, "fresh": item.fresh,
                "existing": item.existing, "call": item.call, "tip": "", "body": true, "open": held(&part, item.call),
                "part": part, "owner": Value::Null, "word": item.word,
                "opens": settled_body(pr, now, kept, &item.kind, &item.id),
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
        json!({"summary": "Settled", "count": items.len(), "open": held("settled", false), "sections": sections})
    }
}
