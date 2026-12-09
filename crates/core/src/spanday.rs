use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::budget::Budget;
use crate::spans::Spans;

const SLOWEST: usize = 5;

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct SpanRow {
    pub span: String,
    pub count: usize,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub over: usize,
    pub budget_ms: Option<f64>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct SpanDay {
    pub day: Option<String>,
    pub spans: Vec<SpanRow>,
    pub slowest: Vec<Map<String, Value>>,
}

impl SpanDay {
    pub fn read(day: &str, text: &str) -> SpanDay {
        let mut lines: Vec<(f64, Map<String, Value>)> = Spans::parsed(text)
            .into_iter()
            .filter_map(|line| Some((line.get("ms")?.as_f64()?, line)))
            .collect();
        let mut by_span: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for (ms, line) in &lines {
            if let Some(span) = line.get("span").and_then(Value::as_str) {
                by_span.entry(span.to_string()).or_default().push(*ms);
            }
        }
        let spans = by_span
            .into_iter()
            .map(|(span, times)| Self::row(span, times))
            .collect();
        lines.sort_by(|one, other| other.0.total_cmp(&one.0));
        SpanDay {
            day: Some(day.to_string()),
            spans,
            slowest: lines
                .into_iter()
                .take(SLOWEST)
                .map(|(_, line)| line)
                .collect(),
        }
    }

    fn row(span: String, mut times: Vec<f64>) -> SpanRow {
        times.sort_by(f64::total_cmp);
        let budget_ms = Budget::ms_of(&span);
        SpanRow {
            count: times.len(),
            p95_ms: Self::nearest_rank(&times, 95),
            max_ms: times.last().copied().unwrap_or_default(),
            over: budget_ms.map_or(0, |budget| times.iter().filter(|ms| **ms > budget).count()),
            budget_ms,
            span,
        }
    }

    fn nearest_rank(sorted: &[f64], percent: usize) -> f64 {
        let rank = (sorted.len() * percent).div_ceil(100).max(1);
        sorted.get(rank - 1).copied().unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/spanday.rs"]
mod tests;
