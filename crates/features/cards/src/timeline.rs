use num_traits::ToPrimitive;
use prw_types::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};

pub(crate) struct Timeline<'a>(pub &'a Value);

impl Timeline<'_> {
    pub(crate) fn bars(&self) -> Vec<Value> {
        let spans: Vec<Option<(i64, i64, bool)>> = list(self.0)
            .iter()
            .map(|repo| {
                let start = clock::parse_ms(text(&repo["start"]))?;
                let end = clock::parse_ms(text(&repo["end"]))?;
                Some((start, end.max(start), truthy(&repo["slow"])))
            })
            .collect();
        let first = spans.iter().flatten().map(|(start, _, _)| *start).min();
        let last = spans.iter().flatten().map(|(_, end, _)| *end).max();
        let (Some(first), Some(last)) = (first, last) else {
            return Vec::new();
        };
        let span = (last - first).max(1).to_f64().unwrap_or(1.0);
        let at = |ms: i64| (ms - first).to_f64().unwrap_or_default() / span;
        spans
            .iter()
            .map(|one| match one {
                Some((start, end, slow)) => {
                    json!({"from": at(*start), "to": at(*end), "slow": slow})
                }
                None => Value::Null,
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/timeline.rs"]
mod tests;
