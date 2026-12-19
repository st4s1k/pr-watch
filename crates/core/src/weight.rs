use serde::Serialize;
use serde_json::{Map, Value};

use crate::spanday::SpanDay;

const WITHIN_MS: f64 = 20_000.0;
const ROUND: &str = "check.round";
const MEASURED: [&str; 6] = [
    "cpu_ms",
    "child_cpu_ms",
    "rest_ms",
    "rest_cpu_ms",
    "rest_child_cpu_ms",
    "mem_mb",
];

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Weight {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest_cpu_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round_cpu_p95_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mem_p95_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mem_max_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round_within_20s_pct: Option<f64>,
}

impl Weight {
    pub fn of(lines: &[&Map<String, Value>]) -> Option<Weight> {
        let rounds: Vec<&Map<String, Value>> = lines
            .iter()
            .copied()
            .filter(|line| line.get("span").and_then(Value::as_str) == Some(ROUND))
            .collect();
        let measured = rounds
            .iter()
            .any(|round| MEASURED.iter().any(|field| round.contains_key(*field)));
        measured.then(|| Weight {
            rest_cpu_pct: Self::median(&Self::rests(&rounds)).map(Self::tenth),
            round_cpu_p95_ms: Self::p95(&Self::sums(&rounds, "cpu_ms", "child_cpu_ms")),
            mem_p95_mb: Self::p95(&Self::values(&rounds, "mem_mb")),
            mem_max_mb: Self::values(&rounds, "mem_mb").last().copied(),
            round_within_20s_pct: Self::within(&rounds),
        })
    }

    fn values(rounds: &[&Map<String, Value>], field: &str) -> Vec<f64> {
        let mut found: Vec<f64> = rounds
            .iter()
            .filter_map(|round| round.get(field)?.as_f64())
            .collect();
        found.sort_by(f64::total_cmp);
        found
    }

    fn sums(rounds: &[&Map<String, Value>], own: &str, child: &str) -> Vec<f64> {
        let mut found: Vec<f64> = rounds
            .iter()
            .filter_map(|round| Self::sum(round, own, child))
            .collect();
        found.sort_by(f64::total_cmp);
        found
    }

    fn sum(round: &Map<String, Value>, own: &str, child: &str) -> Option<f64> {
        match (
            round.get(own).and_then(Value::as_f64),
            round.get(child).and_then(Value::as_f64),
        ) {
            (Some(a), Some(b)) => Some(a + b),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    fn p95(sorted: &[f64]) -> Option<f64> {
        (!sorted.is_empty()).then(|| SpanDay::nearest_rank(sorted, 95))
    }

    fn rests(rounds: &[&Map<String, Value>]) -> Vec<f64> {
        let mut found: Vec<f64> = rounds
            .iter()
            .filter_map(|round| {
                let rest_ms = round.get("rest_ms")?.as_f64().filter(|ms| *ms > 0.0)?;
                Some(Self::sum(round, "rest_cpu_ms", "rest_child_cpu_ms")? / rest_ms * 100.0)
            })
            .collect();
        found.sort_by(f64::total_cmp);
        found
    }

    fn median(sorted: &[f64]) -> Option<f64> {
        let middle = sorted.len() / 2;
        match sorted.len() {
            0 => None,
            len if len % 2 == 1 => sorted.get(middle).copied(),
            _ => Some((sorted.get(middle - 1)? + sorted.get(middle)?) / 2.0),
        }
    }

    fn within(rounds: &[&Map<String, Value>]) -> Option<f64> {
        if rounds.is_empty() {
            return None;
        }
        let within = rounds
            .iter()
            .filter(|round| SpanDay::ms(round) <= WITHIN_MS)
            .count();
        Some(Self::tenth(
            Self::whole(within) / Self::whole(rounds.len()) * 100.0,
        ))
    }

    fn whole(count: usize) -> f64 {
        f64::from(u32::try_from(count).unwrap_or(u32::MAX))
    }

    fn tenth(number: f64) -> f64 {
        (number * 10.0).round() / 10.0
    }
}
