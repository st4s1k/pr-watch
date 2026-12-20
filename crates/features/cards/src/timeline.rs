use num_traits::ToPrimitive;
use prw_answers::panel::PanelSpan;
use prw_types::clock;
use serde_json::Value;

use crate::mineentry::{list, text, truthy};

pub(crate) struct Timeline<'a>(pub &'a Value);

impl Timeline<'_> {
    #[cfg(test)]
    pub(crate) fn bars(&self) -> Vec<Value> {
        self.bars_typed()
            .into_iter()
            .map(|bar| match bar {
                Some(span) => serde_json::json!(span),
                None => Value::Null,
            })
            .collect()
    }

    pub(crate) fn bars_typed(&self) -> Vec<Option<PanelSpan>> {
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
        let at = |ms: i64| {
            ((ms - first).to_f64().unwrap_or_default() / span)
                .to_f32()
                .unwrap_or_default()
        };
        spans
            .iter()
            .map(|one| {
                one.map(|(start, end, slow)| PanelSpan {
                    from: at(start),
                    to: at(end),
                    slow,
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/timeline.rs"]
mod tests;
