use num_traits::ToPrimitive;
use prw_answers::activity::ModelLine;
use prw_core::cli::Cli;
use prw_types::whole::Whole;
use std::path::Path;

use serde_json::Value;

use crate::share::{kind_key, kind_label, kind_place, Pass, Passes};
use crate::units::ConversationUse;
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
    pub fn lines_typed(passes: &'a [Pass], now: i64, allowed: &[Cli]) -> Vec<ModelLine> {
        let since = now - DAYS * 86_400;
        let ends = Pass::slice_ends(passes);
        let claude = allowed
            .contains(&Cli::Claude)
            .then(|| Passes::of_since(passes, since));
        let mut groups: Vec<Group> = Vec::new();
        for (idx, pass) in passes
            .iter()
            .enumerate()
            .filter(|(_, pass)| pass.began >= since && allowed.contains(&pass.cli))
        {
            let until = ends[idx];
            let (model, used) = match pass.cli {
                Cli::Claude => {
                    let conv = claude.as_ref().and_then(|all| all.conversation_of(pass));
                    (
                        conv.and_then(|c| c.models_in(pass.began, until).first().copied())
                            .unwrap_or(NOT_KEPT),
                        conv.map(|c| c.units_in(pass.began, until)),
                    )
                }
                Cli::Agy => {
                    let conv = pass
                        .claude
                        .parse()
                        .ok()
                        .and_then(|id| Cli::Agy.conversation_log(Path::new(&pass.folder), &id))
                        .map(|path| ConversationUse::new(Cli::Agy, path));
                    (
                        conv.as_ref()
                            .and_then(|c| c.models_in(pass.began, until).first().copied())
                            .unwrap_or(NOT_KEPT),
                        conv.as_ref().map(|c| c.units_in(pass.began, until)),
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
                let units = (!used.is_empty())
                    .then(|| Whole::of((spent / used.len().to_f64().unwrap_or_default()).round()));
                let share = (total > 0.0).then(|| Whole::of((spent * 100.0 / total).round()));
                ModelLine {
                    cli: group.cli.word().to_string(),
                    kind: group.kind.to_string(),
                    label: kind_label(group.kind).to_string(),
                    model: group.model.to_string(),
                    passes: group.used.len(),
                    found: None,
                    missed: None,
                    units,
                    share,
                    facts: UsageWords::week_facts(group.used.len(), units, share),
                    cells: UsageWords::week_cells(group.used.len(), units, share),
                }
            })
            .collect()
    }

    pub fn lines(passes: &'a [Pass], now: i64, allowed: &[Cli]) -> Vec<Value> {
        Self::lines_typed(passes, now, allowed)
            .into_iter()
            .map(|line| serde_json::to_value(line).unwrap_or(Value::Null))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/week.rs"]
mod tests;
