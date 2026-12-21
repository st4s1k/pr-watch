use serde_json::{json, Value};

use crate::minebehind::BehindBody;
use crate::mineentry::list;
use crate::minerow::Row;
use crate::minestate::Kind;

#[cfg(any(test, feature = "mocks"))]
static BAND_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub struct MineBand;

impl MineBand {
    #[cfg(any(test, feature = "mocks"))]
    pub fn band_calls() -> usize {
        BAND_CALLS.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn band(answer: &Value, now: i64) -> Value {
        #[cfg(any(test, feature = "mocks"))]
        BAND_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
        rows.sort_by(Row::order);
        let cards: Vec<Value> = rows.iter().map(|row| row.json(answer, now)).collect();
        json!({
            "count": rows.len(), "counts": Self::counts(&rows),
            "cards": cards,
        })
    }

    pub fn keys(answer: &Value) -> Vec<String> {
        list(&answer["myPrs"])
            .iter()
            .map(|pr| Row::of(pr).key())
            .collect()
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

    fn counts(rows: &[Row]) -> Vec<Value> {
        let said = |count: usize, word: &str, strong: bool| json!({"count": count, "word": word, "strong": strong});
        let needing = rows
            .iter()
            .filter(|row| row.needs() && row.kind() != "stopped")
            .count();
        let stopped = rows.iter().filter(|row| row.kind() == "stopped").count();
        let mut calm: Vec<(&str, usize)> = Vec::new();
        for kind in Kind::ALL {
            let Some(word) = kind.count_word() else {
                continue;
            };
            let here = rows
                .iter()
                .filter(|row| !row.needs() && Kind::named(row.kind()) == Some(kind))
                .count();
            match calm.iter_mut().find(|(known, _)| *known == word) {
                Some((_, count)) => *count += here,
                None => calm.push((word, here)),
            }
        }
        let need_word = if needing == 1 {
            "needs you"
        } else {
            "need you"
        };
        let all = std::iter::once(said(needing, need_word, true))
            .chain(std::iter::once(said(stopped, "stopped", false)))
            .chain(
                calm.into_iter()
                    .map(|(word, count)| said(count, word, false)),
            );
        all.filter(|part| part["count"] != 0).collect()
    }
}

#[cfg(test)]
#[path = "tests/mineband.rs"]
mod tests;
