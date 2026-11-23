//! The My PRs band as `prw` draws it (`GET /my-prs`): how many PRs, how many in each state,
//! and each card's row in the band's order. A fold you pressed is kept as open or closed and
//! holds until your next press.
use serde_json::{json, Value};

use crate::minebehind::BehindBody;
use crate::mineentry::{list, truthy};
use crate::minerow::Row;

/// The words under the title after "N need you", each with the kinds it counts; none of a kind leaves its word out.
const COUNTS: [(&[&str], &str); 6] = [
    (&["reviewing"], "reviewing"),
    (&["queued"], "queued"),
    (&["basemoved"], "base moved"),
    (&["unreviewed"], "not reviewed"),
    (&["waiting"], "waiting"),
    (&["clean", "checks"], "clean"),
];

/// The My PRs band.
pub struct MineBand;

impl MineBand {
    /// The band from the status `answer`. `kept` gives a card's kept fold (`true` or `false`) by its key ("orders#12"), none
    /// when you never pressed its row, and a part of its fold by "orders#12 ready".
    pub fn band(answer: &Value, kept: &dyn Fn(&str) -> Option<Value>, now: i64) -> Value {
        Self::build(answer, kept, now, false)
    }

    /// The band for the native window (`/api/my-prs`): every card carries its folded row fact alongside its opened
    /// detail body (`steps`, `fold`, `review`), each part open as `kept` says (the web card's memory), and whether its
    /// Plan is open (`planOpen`, which the Plan row has only in the window; it starts open).
    pub fn window(answer: &Value, kept: &dyn Fn(&str) -> Option<Value>, now: i64) -> Value {
        let mut band = Self::build(answer, kept, now, true);
        let rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
        for card in band["cards"].as_array_mut().into_iter().flatten() {
            let key = card["key"].as_str().unwrap_or_default().to_string();
            let plan = format!("{key} plan");
            card["planOpen"] = json!(kept(&plan).is_none_or(|said| truthy(&said)));
            let extras = rows.iter().find(|row| row.key() == key);
            let extras = extras.map(|row| row.window_extras(answer, now));
            for (field, value) in extras.iter().filter_map(Value::as_object).flatten() {
                card[field] = value.clone();
            }
        }
        let prs: Vec<&Value> = list(&answer["myPrs"]).iter().collect();
        let behind = BehindBody::all_behind(&prs, answer);
        band["rebaseAll"] = json!(if behind.len() > 1 { behind } else { Vec::new() });
        band
    }

    fn build(
        answer: &Value,
        kept: &dyn Fn(&str) -> Option<Value>,
        now: i64,
        always_body: bool,
    ) -> Value {
        let mut rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
        rows.sort_by(Row::order);
        let cards: Vec<Value> = rows
            .iter()
            .map(|row| {
                let (open, fact_open) = if always_body {
                    (true, false)
                } else {
                    let open = row.open(kept(&row.key()).as_ref());
                    (open, open)
                };
                row.json(answer, now, open, fact_open, kept)
            })
            .collect();
        json!({
            "count": rows.len(), "counts": Self::counts(&rows),
            "cards": cards,
        })
    }

    /// Whether the status has a card of this key.
    pub fn has(answer: &Value, key: &str) -> bool {
        list(&answer["myPrs"])
            .iter()
            .map(Row::of)
            .any(|row| row.key() == key)
    }

    /// "2 need you", "1 reviewing", ...: the ones that need you first, and counted only there.
    fn counts(rows: &[Row]) -> Vec<Value> {
        let said = |count: usize, word: &str, strong: bool| json!({"count": count, "word": word, "strong": strong});
        let calm = |kinds: &[&str]| {
            let counted = |row: &&Row| !row.needs() && kinds.contains(&row.kind());
            rows.iter().filter(counted).count()
        };
        let needing = rows.iter().filter(|row| row.needs()).count();
        let rest = COUNTS
            .iter()
            .map(|(kinds, word)| said(calm(kinds), word, false));
        let all = std::iter::once(said(needing, "need you", true)).chain(rest);
        all.filter(|part| part["count"] != 0).collect()
    }
}

#[cfg(test)]
#[path = "tests/mineband.rs"]
mod tests;
