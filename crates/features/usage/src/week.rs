use num_traits::ToPrimitive;
use prw_core::whole::Whole;
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::share::{kind_key, kind_label, kind_place, Pass};
use crate::units;
use crate::words::UsageWords;

const DAYS: i64 = 7;
const NOT_KEPT: &str = "not kept";

pub struct Group<'a> {
    kind: &'a str,
    model: &'static str,
    used: Vec<Option<f64>>,
}

impl<'a> Group<'a> {
    pub fn lines(passes: &'a [Pass], logs: &[PathBuf], now: i64) -> Vec<Value> {
        let since = now - DAYS * 86_400;
        let mut groups: Vec<Group> = Vec::new();
        for pass in passes.iter().filter(|pass| pass.began >= since) {
            let log = units::log_in(logs, &pass.claude);
            let model = log
                .and_then(|log| units::models(log).first().copied())
                .unwrap_or(NOT_KEPT);
            let used = log.map(|log| units::since([log], pass.began));
            let kind = kind_key(&pass.kind);
            match groups
                .iter_mut()
                .find(|one| one.kind == kind && one.model == model)
            {
                Some(group) => group.used.push(used),
                None => groups.push(Group {
                    kind,
                    model,
                    used: vec![used],
                }),
            }
        }
        groups.sort_by_key(|group| (kind_place(group.kind), group.model));
        let total: f64 = groups
            .iter()
            .flat_map(|group| group.used.iter().flatten())
            .sum();
        groups
            .into_iter()
            .map(|group| {
                let used: Vec<f64> = group.used.iter().flatten().copied().collect();
                let spent: f64 = used.iter().sum();
                let units = (!used.is_empty()).then(|| Whole::of((spent / used.len().to_f64().unwrap_or_default()).round()));
                let share = (total > 0.0).then(|| Whole::of((spent * 100.0 / total).round()));
                json!({
                    "kind": group.kind, "label": kind_label(group.kind), "model": group.model,
                    "passes": group.used.len(), "found": null, "missed": null, "units": units, "share": share,
                    "facts": UsageWords::week_facts(group.used.len(), units, share),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/week.rs"]
mod tests;
