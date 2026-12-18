use crate::board::Board;
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};

const SESSION: &str = "session high";
const LOG_HIGH: &str = "log high";
const FOLDS: &str = "folds";
const ROWS: &str = "rows";
const CHART: &str = "chart";
const DAY: &str = "day";

pub struct BoardStore;

impl BoardStore {
    pub fn restore(b: &mut Board, s: &dyn eframe::Storage) {
        b.session_high = s.get_string(SESSION).and_then(|h| h.parse().ok());
        for (key, folded) in object(s, FOLDS) {
            let Some(folded) = folded.as_bool() else {
                continue;
            };
            b.touched.insert(key.clone(), folded);
            if folded {
                b.folded.insert(key);
            } else {
                b.folded.remove(&key);
            }
        }
        for (key, n) in object(s, ROWS) {
            if let Some(n) = n.as_u64() {
                b.rows.insert(key, usize::try_from(n).unwrap_or(usize::MAX));
            }
        }
        for (key, h) in object(s, LOG_HIGH) {
            if let Some(h) = h.as_f64().and_then(|v| v.to_f32()) {
                b.log_high.insert(key, h);
            }
        }
        if let Some(chart) = s
            .get_string(CHART)
            .filter(|c| matches!(c.as_str(), "Week" | "Day" | "5h"))
        {
            b.picks.insert("chart".into(), chart);
        }
        b.day = s.get_string(DAY).and_then(|d| d.parse().ok());
    }

    pub fn keep(b: &Board, s: &mut dyn eframe::Storage) {
        match b.session_high {
            Some(high) => s.set_string(SESSION, high.to_string()),
            None => s.remove_string(SESSION),
        }
        s.set_string(FOLDS, json!(b.touched).to_string());
        s.set_string(ROWS, json!(b.rows).to_string());
        s.set_string(LOG_HIGH, json!(b.log_high).to_string());
        match b.picks.get("chart") {
            Some(chart) => s.set_string(CHART, chart.clone()),
            None => s.remove_string(CHART),
        }
        match b.day {
            Some(day) => s.set_string(DAY, day.to_string()),
            None => s.remove_string(DAY),
        }
    }
}

fn object(s: &dyn eframe::Storage, key: &str) -> Map<String, Value> {
    s.get_string(key)
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}
