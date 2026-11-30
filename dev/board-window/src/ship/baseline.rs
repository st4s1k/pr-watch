use super::warning::Warning;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Baseline(BTreeMap<String, BTreeMap<String, usize>>);

impl Baseline {
    pub fn of(warnings: &BTreeSet<Warning>) -> Baseline {
        let mut counts = Baseline::default();
        for warning in warnings {
            *counts
                .0
                .entry(warning.file.clone())
                .or_default()
                .entry(warning.lint.clone())
                .or_default() += 1;
        }
        counts
    }

    pub fn read(text: &str) -> serde_json::Result<Baseline> {
        let mut kept: Baseline = serde_json::from_str(text)?;
        for (file, lints) in &mut kept.0 {
            lints.retain(|lint, _| !Warning::allowed(file, lint));
        }
        Ok(kept)
    }

    pub fn count(&self, file: &str, lint: &str) -> usize {
        self.0
            .get(file)
            .and_then(|lints| lints.get(lint))
            .copied()
            .unwrap_or(0)
    }

    pub fn rows(&self) -> impl Iterator<Item = (&str, &str, usize)> {
        self.0.iter().flat_map(|(file, lints)| {
            lints
                .iter()
                .map(move |(lint, count)| (file.as_str(), lint.as_str(), *count))
        })
    }
}
