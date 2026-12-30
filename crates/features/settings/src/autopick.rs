use std::collections::BTreeMap;
use std::time::Duration;

use prw_answers::settings::{AutoPickResult, ModelsSnapshot};
use prw_core::cli::models::Models;
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::programs::Programs;
use prw_core::turn::Turn;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::file::ConfigFile;
use crate::table::{self, ModelKindRow};
use crate::Error;

const LIMIT: Duration = Duration::from_secs(60);
const BY_PICK: &str = "window: settings auto-pick";
const BY_UNDO: &str = "window: settings auto-pick undo";

struct PickedSlot {
    model: String,
    effort: String,
    executor: Option<String>,
}

pub struct AutoPick;

impl AutoPick {
    pub fn run(
        state_dir: &StateDir,
        programs: &dyn Programs,
        provider: &dyn Provider,
    ) -> Result<AutoPickResult, Error> {
        let settings = Settings::of(state_dir);
        let providers = Providers::with(state_dir, programs);
        let default = Cli::default_for(&settings, &|cli| providers.standing_for(cli));
        let cli = if providers.standing_for(default).is_in() {
            default
        } else if providers.standing_for(default.other()).is_in() {
            default.other()
        } else {
            return Err(Error::Refused("No AI provider is signed in.".into()));
        };
        let models = Models::live(cli, state_dir);
        Self::run_with(state_dir, cli, &models, provider, cfg!(feature = "plus"))
    }

    pub fn run_with(
        state_dir: &StateDir,
        cli: Cli,
        models: &Models,
        provider: &dyn Provider,
        plus: bool,
    ) -> Result<AutoPickResult, Error> {
        if models.items().is_empty() {
            return Err(Error::Refused(format!(
                "No models available for {}.",
                cli.name()
            )));
        }
        let slots = table::model_kind_rows(plus);
        let prompt = Self::prompt(cli, models, &slots);
        let small = cli.provider().info().smallest;
        let flags = models.flags(small.model, small.effort, "");
        let folder = state_dir.turn_scratch();
        let reply = provider.turn(&Turn {
            cli,
            name: "PR Watch \u{b7} auto-pick models",
            prompt: &prompt,
            folder: &folder,
            reads: &[],
            flags: &flags,
            limit: LIMIT,
            no_tools: true,
            use_credits: Cli::agy_use_credits(&Settings::of(state_dir)),
        })?;
        let picks = Self::parse_and_validate(&reply, models, &slots)?;
        let snapshot_slots = Self::apply_atomic(state_dir, cli, &picks)?;
        let updated = picks.len();
        let unit = if updated == 1 { "slot" } else { "slots" };
        Ok(AutoPickResult {
            cli: cli.word().into(),
            cli_name: cli.name().into(),
            updated,
            summary: format!("Updated {updated} model {unit} for {}.", cli.name()),
            snapshot: ModelsSnapshot {
                cli: cli.word().into(),
                slots: snapshot_slots,
            },
        })
    }

    pub fn restore(state_dir: &StateDir, snapshot: &ModelsSnapshot) -> Result<String, Error> {
        let cli = Cli::parse(&snapshot.cli)
            .ok_or_else(|| Error::Refused(format!("Unknown provider: {}", snapshot.cli)))?;
        let valid_slots = table::model_kind_rows(true);
        for kind in snapshot.slots.keys() {
            if !valid_slots.iter().any(|row| row.kind == kind) {
                return Err(Error::Refused(format!("Unknown session kind: {kind}")));
            }
        }
        ConfigFile::of(state_dir).edit(true, BY_UNDO, |merged| {
            *merged = ConfigFile::moved(merged);
            for (kind, prior) in &snapshot.slots {
                match prior {
                    Some(value) => ConfigFile::put(
                        merged,
                        &["auto_review", "models", cli.word(), kind],
                        value.clone(),
                    ),
                    None => {
                        ConfigFile::remove(merged, &["auto_review", "models", cli.word(), kind]);
                    }
                }
            }
            ConfigFile::prune_empty(merged, &["auto_review", "models", cli.word()]);
            Ok((true, ()))
        })?;
        Ok(format!("Restored prior models for {}.", cli.name()))
    }

    fn prompt(cli: Cli, models: &Models, slots: &[ModelKindRow]) -> String {
        let mut out = String::new();
        out.push_str("Choose the best model and effort for each PR Watch session kind on ");
        out.push_str(cli.name());
        out.push_str(".\n");
        out.push_str("\nAvailable models (use exact id and supported efforts only):\n");
        for model in models.items() {
            let efforts = model.efforts.join(", ");
            let tag = if Models::is_orchestrator(&model.id) {
                " [orchestrator]"
            } else {
                ""
            };
            out.push_str("- ");
            out.push_str(&model.id);
            out.push_str(" (");
            out.push_str(&model.name);
            out.push(')');
            out.push_str(tag);
            out.push_str(": efforts=[");
            out.push_str(&efforts);
            out.push_str("]\n");
        }
        let executors = models.executor_choices();
        if models.has_any_orchestrator() && !executors.is_empty() {
            let names: Vec<&str> = executors.iter().map(|(id, _)| id.as_str()).collect();
            out.push_str("\nOptional executor ids for orchestrator models: ");
            out.push_str(&names.join(", "));
            out.push('\n');
        }
        out.push_str("\nSession kinds to assign:\n");
        for row in slots {
            out.push_str("- ");
            out.push_str(row.kind);
            out.push_str(": ");
            out.push_str(row.label);
            out.push('\n');
        }
        out.push_str(
            "\nGuidance:\n\
- Deep review, private first review, planning, and building: use a strong model at high effort.\n\
- Rechecks, conflict, failing checks, answering your session, local work, chat, and fix: use a balanced mid-tier model at medium or high effort.\n\
- Description-only pass: use a fast light model at low effort.\n\
\nReply with ONLY a single JSON object mapping each session kind to {\"model\": \"<id>\", \"effort\": \"<effort>\"}. No prose or commentary.\n",
        );
        out
    }

    fn strip_fences(reply: &str) -> &str {
        let trimmed = reply.trim();
        let Some(after_open) = trimmed.strip_prefix("```") else {
            return trimmed;
        };
        let Some(nl) = after_open.find('\n') else {
            return trimmed;
        };
        let body = &after_open[nl + 1..];
        body.trim_end()
            .strip_suffix("```")
            .map_or(trimmed, str::trim)
    }

    fn parse_and_validate(
        reply: &str,
        models: &Models,
        slots: &[ModelKindRow],
    ) -> Result<BTreeMap<String, PickedSlot>, Error> {
        let clean = Self::strip_fences(reply);
        let parsed: Value = serde_json::from_str(clean)
            .map_err(|_| Error::Refused("Could not read AI reply as JSON.".into()))?;
        let Some(map) = parsed.as_object() else {
            return Err(Error::Refused("AI reply must be a JSON object.".into()));
        };
        if map.is_empty() {
            return Err(Error::Refused("AI returned no model picks.".into()));
        }
        let model_choices = models.model_choices();
        let executor_choices = models.executor_choices();
        let mut picks = BTreeMap::new();
        for (kind, entry) in map {
            if !slots.iter().any(|row| row.kind == kind) {
                return Err(Error::Refused(format!("Unknown session kind: {kind}")));
            }
            let Some(obj) = entry.as_object() else {
                return Err(Error::Refused(format!("Invalid model pick for {kind}.")));
            };
            let Some(model) = obj
                .get("model")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
            else {
                return Err(Error::Refused(format!("Missing model for {kind}.")));
            };
            let Some(effort) = obj
                .get("effort")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
            else {
                return Err(Error::Refused(format!("Missing effort for {kind}.")));
            };
            if !model_choices.iter().any(|(id, _)| id == model) {
                return Err(Error::Refused(format!("Unknown model for {kind}: {model}")));
            }
            if !models
                .effort_choices_for(model)
                .iter()
                .any(|(id, _)| id == effort)
            {
                return Err(Error::Refused(format!(
                    "Unsupported effort for {kind} ({model}): {effort}"
                )));
            }
            let executor = match obj.get("executor") {
                None | Some(Value::Null) => None,
                Some(Value::String(text)) => {
                    let trimmed = text.trim();
                    if trimmed.is_empty() {
                        None
                    } else if Models::is_orchestrator(model)
                        && executor_choices.iter().any(|(id, _)| id == trimmed)
                    {
                        Some(trimmed.to_string())
                    } else {
                        return Err(Error::Refused(format!(
                            "Unsupported executor for {kind}: {trimmed}"
                        )));
                    }
                }
                Some(_) => return Err(Error::Refused(format!("Invalid executor for {kind}."))),
            };
            picks.insert(
                kind.clone(),
                PickedSlot {
                    model: model.to_string(),
                    effort: effort.to_string(),
                    executor,
                },
            );
        }
        Ok(picks)
    }

    fn apply_atomic(
        state_dir: &StateDir,
        cli: Cli,
        picks: &BTreeMap<String, PickedSlot>,
    ) -> Result<BTreeMap<String, Option<Value>>, Error> {
        ConfigFile::of(state_dir).edit(true, BY_PICK, |merged| {
            *merged = ConfigFile::moved(merged);
            let mut snapshot = BTreeMap::new();
            for (kind, pick) in picks {
                let prior = merged["auto_review"]["models"][cli.word()]
                    .get(kind)
                    .cloned();
                snapshot.insert(kind.clone(), prior);
                ConfigFile::put(
                    merged,
                    &["auto_review", "models", cli.word(), kind, "model"],
                    json!(pick.model),
                );
                ConfigFile::put(
                    merged,
                    &["auto_review", "models", cli.word(), kind, "effort"],
                    json!(pick.effort),
                );
                if Models::is_orchestrator(&pick.model) {
                    if let Some(executor) = &pick.executor {
                        ConfigFile::put(
                            merged,
                            &["auto_review", "models", cli.word(), kind, "executor"],
                            json!(executor),
                        );
                    }
                } else {
                    ConfigFile::remove(
                        merged,
                        &["auto_review", "models", cli.word(), kind, "executor"],
                    );
                }
            }
            Ok((true, snapshot))
        })
    }
}

#[cfg(test)]
#[path = "tests/autopick.rs"]
mod tests;
