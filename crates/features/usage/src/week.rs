//! Activity's numbers of the week (`models` of GET /api/activity): one line per kind of session and the model it ran
//! with, so a trial of a cheaper model can be judged. The sessions started in the last 7 days; a session's model is the
//! one most of its replies name in its Claude Code log ("not kept" with no log), its use the units of that log since it
//! began (units.rs). Neither the new findings a pass made nor the ones it missed are kept per pass: both are null.
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::share::{kind_key, kind_label, kind_place, Pass};
use crate::units;

const DAYS: i64 = 7;
const NOT_KEPT: &str = "not kept";

/// A line's kind and model, and each of its passes' units: None for one with no log.
type Group<'a> = ((&'a str, &'static str), Vec<Option<f64>>);

/// The lines, in Settings' order of kinds, then by model: kind, label, model, passes, found, missed, units (a pass;
/// null with no log) and share (% of all the lines' units; null with none). `logs`: Claude Code's (`units::all_logs`).
pub fn lines(passes: &[Pass], logs: &[PathBuf], now: i64) -> Vec<Value> {
    let since = now - DAYS * 86_400;
    let mut groups: Vec<Group> = Vec::new();
    for pass in passes.iter().filter(|pass| pass.began >= since) {
        let log = units::log_in(logs, &pass.claude);
        let model = log
            .and_then(|log| units::models(log).first().copied())
            .unwrap_or(NOT_KEPT);
        let used = log.map(|log| units::since([log], pass.began));
        let key = (kind_key(&pass.kind), model);
        match groups.iter_mut().find(|(one, _)| *one == key) {
            Some((_, uses)) => uses.push(used),
            None => groups.push((key, vec![used])),
        }
    }
    groups.sort_by_key(|((kind, model), _)| (kind_place(kind), *model));
    let total: f64 = groups
        .iter()
        .flat_map(|(_, uses)| uses.iter().flatten())
        .sum();
    groups
        .into_iter()
        .map(|((kind, model), uses)| {
            let used: Vec<f64> = uses.iter().flatten().copied().collect();
            let spent: f64 = used.iter().sum();
            let units = (!used.is_empty()).then(|| (spent / used.len() as f64).round() as i64);
            let share = (total > 0.0).then(|| (spent * 100.0 / total).round() as i64);
            json!({
                "kind": kind, "label": kind_label(kind), "model": model, "passes": uses.len(),
                "found": null, "missed": null, "units": units, "share": share,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/week.rs"]
mod tests;
