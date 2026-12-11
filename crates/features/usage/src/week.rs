use num_traits::ToPrimitive;
use prw_core::cli::Cli;
use prw_types::whole::Whole;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::share::{kind_key, kind_label, kind_place, Pass};
use crate::units;
use crate::words::UsageWords;

const DAYS: i64 = 7;
const NOT_KEPT: &str = "not kept";

pub struct Group<'a> {
    cli: Cli,
    kind: &'a str,
    model: &'static str,
    used: Vec<Option<f64>>,
}

impl<'a> Group<'a> {
    pub fn lines(passes: &'a [Pass], logs: &[PathBuf], now: i64, allowed: &[Cli]) -> Vec<Value> {
        let since = now - DAYS * 86_400;
        let mut groups: Vec<Group> = Vec::new();
        for pass in passes
            .iter()
            .filter(|pass| pass.began >= since && allowed.contains(&pass.cli))
        {
            let (model, used) = match pass.cli {
                Cli::Claude => {
                    let log = units::log_in(logs, &pass.claude);
                    (
                        log.and_then(|log| units::models(log).first().copied())
                            .unwrap_or(NOT_KEPT),
                        log.map(|log| units::since([log], pass.began)),
                    )
                }
                Cli::Agy => {
                    let log = pass
                        .claude
                        .parse()
                        .ok()
                        .and_then(|id| Cli::Agy.conversation_log(Path::new(""), &id));
                    (
                        log.as_deref()
                            .and_then(|log| units::models_for(Cli::Agy, log).first().copied())
                            .unwrap_or(NOT_KEPT),
                        log.as_deref()
                            .map(|log| units::since_for(Cli::Agy, log, pass.began)),
                    )
                }
            };
            let kind = kind_key(&pass.kind);
            match groups
                .iter_mut()
                .find(|one| one.cli == pass.cli && one.kind == kind && one.model == model)
            {
                Some(group) => group.used.push(used),
                None => groups.push(Group {
                    cli: pass.cli,
                    kind,
                    model,
                    used: vec![used],
                }),
            }
        }
        groups.sort_by_key(|group| {
            (
                group.cli != Cli::Claude,
                kind_place(group.kind),
                group.model,
            )
        });
        let total_of = |cli: Cli| -> f64 {
            groups
                .iter()
                .filter(|group| group.cli == cli)
                .flat_map(|group| group.used.iter().flatten())
                .sum()
        };
        let totals = [
            (Cli::Claude, total_of(Cli::Claude)),
            (Cli::Agy, total_of(Cli::Agy)),
        ];
        groups
            .into_iter()
            .map(|group| {
                let total = totals
                    .iter()
                    .find(|(cli, _)| *cli == group.cli)
                    .map_or(0.0, |(_, sum)| *sum);
                let used: Vec<f64> = group.used.iter().flatten().copied().collect();
                let spent: f64 = used.iter().sum();
                let units = (!used.is_empty()).then(|| {
                    Whole::of((spent / used.len().to_f64().unwrap_or_default()).round())
                });
                let share = (total > 0.0).then(|| Whole::of((spent * 100.0 / total).round()));
                json!({
                    "cli": group.cli.word(),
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
