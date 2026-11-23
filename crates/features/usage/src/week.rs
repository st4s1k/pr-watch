//! Activity's numbers of the week (`models` of GET /api/activity): one line per kind of session and the model it ran
//! with, so a trial of a cheaper model can be judged. The sessions started in the last 7 days; a session's model is the
//! one most of its replies name in its Claude Code log ("not kept" with no log), its use the units of that log since it
//! began (units.rs). Neither the new findings a pass made nor the ones it missed are kept per pass: both are null.
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::share::{kind_key, kind_label, kind_place, Pass};
use crate::units;
use crate::words::UsageWords;

const DAYS: i64 = 7;
const NOT_KEPT: &str = "not kept";

/// One line of the week: a kind and a model, and each of its passes' units: None for one with no log.
pub struct Group<'a> {
    kind: &'a str,
    model: &'static str,
    used: Vec<Option<f64>>,
}

impl<'a> Group<'a> {
    /// The lines, in Settings' order of kinds, then by model: kind, label, model, passes, found, missed, units (a pass;
    /// null with no log), share (% of all the lines' units; null with none) and facts (the words of those, as the line
    /// says them). `logs`: Claude Code's (`units::all_logs`).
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
                let units = (!used.is_empty()).then(|| (spent / used.len() as f64).round() as i64);
                let share = (total > 0.0).then(|| (spent * 100.0 / total).round() as i64);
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
