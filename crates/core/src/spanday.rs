use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::budget::{Budget, BUDGETS};
use crate::spans::Spans;
use crate::weight::Weight;

const SLOWEST: usize = 5;
const PER_VERSION: [&str; 3] = ["check.round", "window.frame", "page.read"];

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct SpanRow {
    pub span: String,
    pub count: usize,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub over: usize,
    pub budget_ms: Option<f64>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct VersionDay {
    pub v: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    pub spans: Vec<SpanRow>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct SpanDay {
    pub day: Option<String>,
    pub spans: Vec<SpanRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<VersionDay>,
    pub slowest: Vec<Map<String, Value>>,
}

impl SpanDay {
    pub fn read(day: &str, text: &str) -> SpanDay {
        let mut lines: Vec<Map<String, Value>> = Spans::parsed(text)
            .into_iter()
            .filter(|line| line.get("ms").and_then(Value::as_f64).is_some())
            .collect();
        let everything: Vec<&Map<String, Value>> = lines.iter().collect();
        let spans = Self::rows(&everything);
        let weight = Weight::of(&everything);
        let versions = Self::versions(&everything);
        lines.sort_by(|one, other| Self::ms(other).total_cmp(&Self::ms(one)));
        SpanDay {
            day: Some(day.to_string()),
            spans,
            weight,
            versions,
            slowest: lines.into_iter().take(SLOWEST).collect(),
        }
    }

    fn versions(lines: &[&Map<String, Value>]) -> Vec<VersionDay> {
        let mut by_version: BTreeMap<String, Vec<&Map<String, Value>>> = BTreeMap::new();
        for line in lines {
            if let Some(v) = line.get("v").and_then(Value::as_str) {
                by_version.entry(v.to_string()).or_default().push(line);
            }
        }
        let mut versions: Vec<VersionDay> = by_version
            .into_iter()
            .map(|(v, own)| {
                let named: Vec<&Map<String, Value>> = own
                    .iter()
                    .copied()
                    .filter(|line| Self::named_in(line, &PER_VERSION))
                    .collect();
                VersionDay {
                    v,
                    weight: Weight::of(&own),
                    spans: Self::rows(&named),
                }
            })
            .collect();
        versions.sort_by_key(|one| prw_types::version::Version::parse(&one.v));
        versions
    }

    fn named_in(line: &Map<String, Value>, names: &[&str]) -> bool {
        line.get("span")
            .and_then(Value::as_str)
            .is_some_and(|span| names.contains(&span))
    }

    fn rows(lines: &[&Map<String, Value>]) -> Vec<SpanRow> {
        let mut by_span: BTreeMap<String, Vec<&Map<String, Value>>> = BTreeMap::new();
        for line in lines {
            if let Some(span) = line.get("span").and_then(Value::as_str) {
                by_span.entry(span.to_string()).or_default().push(line);
            }
        }
        by_span
            .into_iter()
            .map(|(span, entries)| Self::row(span, &entries))
            .collect()
    }

    pub(crate) fn ms(line: &Map<String, Value>) -> f64 {
        line.get("ms").and_then(Value::as_f64).unwrap_or_default()
    }

    pub(crate) fn nearest_rank(sorted: &[f64], percent: usize) -> f64 {
        let rank = (sorted.len() * percent).div_ceil(100).max(1);
        sorted.get(rank - 1).copied().unwrap_or_default()
    }

    fn row(span: String, entries: &[&Map<String, Value>]) -> SpanRow {
        let mut times: Vec<f64> = entries.iter().copied().map(Self::ms).collect();
        times.sort_by(f64::total_cmp);
        let budget = Budget::of(BUDGETS, &span);
        let over = budget.map_or(0, |budget| {
            entries
                .iter()
                .filter(|line| {
                    let ms = Self::ms(line);
                    let own_ms = line.get("own_ms").and_then(Value::as_f64);
                    let busy = line.get("busy").and_then(Value::as_bool) == Some(true);
                    budget.is_over(ms, own_ms, busy)
                })
                .count()
        });
        SpanRow {
            count: times.len(),
            p50_ms: Self::nearest_rank(&times, 50),
            p95_ms: Self::nearest_rank(&times, 95),
            max_ms: times.last().copied().unwrap_or_default(),
            over,
            budget_ms: budget.map(|budget| budget.ms),
            span,
        }
    }
}

#[cfg(test)]
#[path = "tests/spanday.rs"]
mod tests;
