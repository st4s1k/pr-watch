// What the window keeps for the next start (the item, 2026-10-30): the left column's width, the cards you folded or
// opened (a card never touched is as at first), each list's rows pick, and the Week or Day pick with its day. Eframe
// saves on a normal close, so Restart to update keeps them too.
use crate::{columns, Board};
use eframe::Storage;
use serde_json::{json, Value};

const LEFT: &str = "left column";
const SESSION: &str = "session high"; // the session view's height, only once dragged
const FOLDS: &str = "folds"; // {card: folded}, only the cards you touched
const ROWS: &str = "rows"; // {list: how many rows}, usize::MAX for all
const CHART: &str = "chart"; // "Week" or "Day"
const DAY: &str = "day"; // the Day view's day, ms

fn object(s: &dyn Storage, key: &str) -> serde_json::Map<String, Value> {
    s.get_string(key)
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn restore(b: &mut Board, s: &dyn Storage) {
    b.left = s.get_string(LEFT).and_then(|w| w.parse().ok()).unwrap_or(columns::LEFT);
    b.session_high = s.get_string(SESSION).and_then(|h| h.parse().ok());
    for (key, folded) in object(s, FOLDS) {
        let Some(folded) = folded.as_bool() else { continue };
        b.touched.insert(key.clone(), folded);
        if folded {
            b.folded.insert(key);
        } else {
            b.folded.remove(&key);
        }
    }
    for (key, n) in object(s, ROWS) {
        if let Some(n) = n.as_u64() {
            b.rows.insert(key, n as usize);
        }
    }
    if let Some(chart) = s.get_string(CHART).filter(|c| c == "Week" || c == "Day") {
        b.picks.insert("chart".into(), chart);
    }
    b.day = s.get_string(DAY).and_then(|d| d.parse().ok());
}

pub fn save(b: &Board, s: &mut dyn Storage) {
    s.set_string(LEFT, b.left.to_string());
    match b.session_high {
        Some(high) => s.set_string(SESSION, high.to_string()),
        None => s.remove_string(SESSION),
    }
    s.set_string(FOLDS, json!(b.touched).to_string());
    s.set_string(ROWS, json!(b.rows).to_string());
    match b.picks.get("chart") {
        Some(chart) => s.set_string(CHART, chart.clone()),
        None => s.remove_string(CHART),
    }
    match b.day {
        Some(day) => s.set_string(DAY, day.to_string()),
        None => s.remove_string(DAY),
    }
}
