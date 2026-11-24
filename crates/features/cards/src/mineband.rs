use serde_json::{json, Value};

use crate::minebehind::BehindBody;
use crate::mineentry::list;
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
    pub fn band(answer: &Value, now: i64) -> Value {
        let mut rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
        rows.sort_by(Row::order);
        let cards: Vec<Value> = rows.iter().map(|row| row.json(answer, now)).collect();
        json!({
            "count": rows.len(), "counts": Self::counts(&rows),
            "cards": cards,
        })
    }

    pub fn window(answer: &Value, now: i64) -> Value {
        let mut band = Self::band(answer, now);
        let rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
        for card in band["cards"].as_array_mut().into_iter().flatten() {
            let key = card["key"].as_str().unwrap_or_default().to_string();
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
