use std::fs;
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde_json::json;

use crate::cli::model::Model;
use crate::cli::modelflags::ModelFlags;
use crate::cli::modelsfile::ModelsFile;
use crate::cli::runson::RunsOn;
use crate::cli::Cli;
use crate::log::OrLog;
use crate::process;
use crate::session::EnvError;
use prw_types::statedir::StateDir;

const REFRESH_LIMIT: Duration = Duration::from_secs(20);
const STALE_AFTER: Duration = Duration::from_hours(24);

const CLAUDE_MODELS: [(&str, &str); 4] = [
    ("opus", "Opus"),
    ("fable", "Fable"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
];

const CLAUDE_EFFORTS: [(&str, &str); 5] = [
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("xhigh", "Extra high"),
    ("max", "Max"),
];

const EFFORT_WORDS: [(&str, &str, &str); 5] = [
    ("low", "Low", "Low"),
    ("medium", "Medium", "Medium"),
    ("high", "High", "High"),
    ("xhigh", "Extra high", "XHigh"),
    ("max", "Max", "Max"),
];

struct Orchestrator {
    id: &'static str,
    name: &'static str,
    planner_id: &'static str,
    default_executor_id: &'static str,
    efforts: &'static [&'static str],
}

struct FallbackModel {
    id: &'static str,
    name: &'static str,
    efforts: &'static [&'static str],
}

const DEFAULT_EXECUTOR_ID: &str = "gemini-4-hydrogen";

const ORCHESTRATORS: [Orchestrator; 2] = [
    Orchestrator {
        id: "gemini-pro-orchestrator-neon",
        name: "Orchestrator (Neon)",
        planner_id: "gemini-4-neon",
        default_executor_id: DEFAULT_EXECUTOR_ID,
        efforts: &["low", "medium", "high", "xhigh"],
    },
    Orchestrator {
        id: "gemini-pro-orchestrator",
        name: "Orchestrator (Carbon)",
        planner_id: "gemini-4-carbon",
        default_executor_id: DEFAULT_EXECUTOR_ID,
        efforts: &["low", "medium", "high"],
    },
];

const FALLBACK_AGY: [FallbackModel; 8] = [
    FallbackModel {
        id: "gemini-4-neon",
        name: "Gemini Neon",
        efforts: &["low", "medium", "high", "xhigh"],
    },
    FallbackModel {
        id: "gemini-4-carbon",
        name: "Gemini Carbon",
        efforts: &["low", "medium", "high"],
    },
    FallbackModel {
        id: "gemini-helium",
        name: "Gemini Helium",
        efforts: &["low", "medium", "high", "xhigh"],
    },
    FallbackModel {
        id: "gemini-4-hydrogen",
        name: "Gemini Hydrogen",
        efforts: &["low", "medium", "high", "xhigh"],
    },
    FallbackModel {
        id: "gemini-pro-orchestrator-neon",
        name: "Orchestrator (Neon)",
        efforts: &["low", "medium", "high", "xhigh"],
    },
    FallbackModel {
        id: "gemini-pro-orchestrator",
        name: "Orchestrator (Carbon)",
        efforts: &["low", "medium", "high"],
    },
    FallbackModel {
        id: "claude-opus-5-5",
        name: "Claude Opus 5.5",
        efforts: &["low", "medium", "high"],
    },
    FallbackModel {
        id: "claude-sonnet-5-5",
        name: "Claude Sonnet 5.5",
        efforts: &["low", "medium", "high"],
    },
];

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Models {
    #[serde(default)]
    models: Vec<Model>,
}

impl Models {
    pub const CACHE_FILE: &str = "agy-models.json";
    pub const DEFAULT_EXECUTOR: &str = DEFAULT_EXECUTOR_ID;

    pub fn from_models(models: Vec<Model>) -> Models {
        Models { models }
    }

    pub fn of(cli: Cli, state_dir: &StateDir) -> Models {
        match cli {
            Cli::Claude => Self::claude(),
            Cli::Agy => Models {
                models: ModelsFile::read(&state_dir.join(Self::CACHE_FILE))
                    .unwrap_or_else(Self::fallback_agy),
            },
        }
    }

    pub fn live(cli: Cli, state_dir: &StateDir) -> Models {
        match cli {
            Cli::Claude => Self::claude(),
            Cli::Agy => Self::refresh(state_dir).unwrap_or_else(|_| Self::of(Cli::Agy, state_dir)),
        }
    }

    pub fn claude() -> Models {
        let efforts: Vec<String> = CLAUDE_EFFORTS
            .iter()
            .map(|(word, _)| (*word).into())
            .collect();
        let models = CLAUDE_MODELS
            .iter()
            .map(|(id, name)| Model {
                id: (*id).into(),
                name: (*name).into(),
                efforts: efforts.clone(),
            })
            .collect();
        Models { models }
    }

    pub fn agy_defaults() -> Models {
        Models {
            models: Self::fallback_agy(),
        }
    }

    fn fallback_agy() -> Vec<Model> {
        FALLBACK_AGY
            .iter()
            .map(|one| Model {
                id: one.id.into(),
                name: one.name.into(),
                efforts: one.efforts.iter().map(|effort| (*effort).into()).collect(),
            })
            .collect()
    }

    pub fn face(state_dir: &StateDir, cli: Cli, model: &RunsOn) -> String {
        let models = Models::of(cli, state_dir);
        let name = models
            .items()
            .iter()
            .find(|one| one.id == model.name)
            .map_or("Default", |one| one.name.as_str());
        let effort = Some(model.effort.as_str())
            .filter(|effort| !effort.is_empty())
            .unwrap_or("default");
        format!("{name} \u{b7} {effort}")
    }

    pub fn items(&self) -> &[Model] {
        &self.models
    }

    pub fn parse_agy(text: &str) -> Vec<Model> {
        let mut models: Vec<Model> = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let Some((raw_id, raw_name)) = Self::split_line(line) else {
                continue;
            };
            if raw_id.contains("orchestrator") {
                if let Some(orch) = ORCHESTRATORS.iter().find(|one| one.id == raw_id) {
                    if !models.iter().any(|model| model.id == orch.id) {
                        models.push(Model {
                            id: orch.id.into(),
                            name: if raw_name.is_empty() {
                                orch.name.into()
                            } else {
                                raw_name.to_string()
                            },
                            efforts: orch.efforts.iter().map(|effort| (*effort).into()).collect(),
                        });
                    }
                }
                continue;
            }
            let (id, name, effort) = Self::strip_effort(raw_id, raw_name);
            if let Some(existing) = models.iter_mut().find(|model| model.id == id) {
                if let Some(effort) = effort {
                    if !existing.efforts.iter().any(|e| e == effort) {
                        existing.efforts.push(effort.into());
                    }
                }
            } else {
                models.push(Model {
                    id: id.into(),
                    name: name.into(),
                    efforts: effort.into_iter().map(String::from).collect(),
                });
            }
        }
        for model in &mut models {
            model.efforts.sort_by_key(|effort| {
                EFFORT_WORDS
                    .iter()
                    .position(|(word, _, _)| word == effort)
                    .unwrap_or(EFFORT_WORDS.len())
            });
        }
        models
    }

    fn split_line(line: &str) -> Option<(&str, &str)> {
        if let Some((id, name)) = line.split_once('\t') {
            let (id, name) = (id.trim(), name.trim());
            if !id.is_empty() && !name.is_empty() {
                return Some((id, name));
            }
        }
        let at = line.find("  ")?;
        let id = line[..at].trim();
        let name = line[at..].trim();
        (!id.is_empty() && !name.is_empty() && !id.contains(' ')).then_some((id, name))
    }

    fn strip_effort<'a>(id: &'a str, name: &'a str) -> (&'a str, &'a str, Option<&'static str>) {
        for (effort, _, suffix) in EFFORT_WORDS {
            let dash = format!("-{effort}");
            if let Some(base_id) = id.strip_suffix(&dash) {
                let tag = format!(" ({suffix})");
                let base_name = name.strip_suffix(&tag).unwrap_or(name);
                return (base_id, base_name, Some(effort));
            }
        }
        (id, name, None)
    }

    pub fn refresh_if_stale(state_dir: &StateDir) {
        let path = state_dir.join(Self::CACHE_FILE);
        let fresh = fs::metadata(&path)
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age < STALE_AFTER);
        if !fresh {
            if let Err(why) = Self::refresh(state_dir) {
                tracing::debug!(%why, "could not refresh stale models cache");
            }
        }
    }

    pub fn refresh(state_dir: &StateDir) -> Result<Models, EnvError> {
        let program = Cli::Agy.program()?;
        let mut command = Command::new(program);
        command.arg("models");
        let Ok(reply) = process::run(command, "agy models", REFRESH_LIMIT) else {
            return Ok(Self::of(Cli::Agy, state_dir));
        };
        let models = Self::parse_agy(&reply.out);
        if models.is_empty() {
            return Ok(Self::of(Cli::Agy, state_dir));
        }
        let path = state_dir.join(Self::CACHE_FILE);
        if let Ok(text) = serde_json::to_string(&models) {
            crate::safefile::SafeFile::write(&path, text.as_bytes()).or_log("models cache");
        }
        Ok(Models { models })
    }

    pub fn is_orchestrator(model: &str) -> bool {
        ORCHESTRATORS.iter().any(|one| one.id == model)
    }

    pub fn has_orchestrator(&self, model: &str) -> bool {
        Self::is_orchestrator(model) && self.models.iter().any(|one| one.id == model)
    }

    pub fn has_any_orchestrator(&self) -> bool {
        self.models.iter().any(|one| Self::is_orchestrator(&one.id))
    }

    pub fn default_executor_for(model: &str) -> Option<&'static str> {
        ORCHESTRATORS
            .iter()
            .find(|one| one.id == model)
            .map(|one| one.default_executor_id)
    }

    pub fn executor_choices(&self) -> Vec<(String, String)> {
        self.models
            .iter()
            .filter(|model| !Self::is_orchestrator(&model.id))
            .map(|model| (model.id.clone(), model.name.clone()))
            .collect()
    }

    pub fn kept_executor(&self, model: &str, executor: &str) -> String {
        if !Self::is_orchestrator(model)
            || executor.is_empty()
            || executor == "default"
            || Self::is_orchestrator(executor)
        {
            return String::new();
        }
        if self.models.iter().any(|one| one.id == executor) {
            executor.to_string()
        } else {
            String::new()
        }
    }

    pub fn kept(&self, model: &str, effort: &str) -> (String, String) {
        let model = if model.is_empty() || model == "default" {
            String::new()
        } else if self.models.iter().any(|one| one.id == model) {
            model.to_string()
        } else {
            String::new()
        };
        let effort = if effort.is_empty() || effort == "default" {
            String::new()
        } else {
            let allowed = if model.is_empty() {
                self.all_efforts().contains(&effort)
            } else {
                self.models
                    .iter()
                    .find(|one| one.id == model)
                    .is_some_and(|one| one.efforts.iter().any(|e| e == effort))
            };
            if allowed {
                effort.to_string()
            } else {
                String::new()
            }
        };
        (model, effort)
    }

    pub fn over(&self, base: RunsOn, model: &str, effort: &str, executor: &str) -> RunsOn {
        let (model, effort) = if model.is_empty() {
            (String::new(), self.kept(&base.name, effort).1)
        } else {
            self.kept(model, effort)
        };
        let or_base = |own: String, base: String| if own.is_empty() { base } else { own };
        let name = or_base(model, base.name);
        let effort = or_base(effort, base.effort);
        let executor = if Self::is_orchestrator(&name) {
            let own_exec = self.kept_executor(&name, executor);
            let base_exec = self.kept_executor(&name, &base.executor);
            or_base(own_exec, base_exec)
        } else {
            String::new()
        };
        RunsOn {
            name,
            effort,
            executor,
        }
    }

    fn display_and_efforts(&self, id: &str) -> (String, Vec<String>) {
        if let Some(found) = self.models.iter().find(|one| one.id == id) {
            return (found.name.clone(), found.efforts.clone());
        }
        if let Some(fallback) = FALLBACK_AGY.iter().find(|one| one.id == id) {
            return (
                fallback.name.into(),
                fallback.efforts.iter().map(|e| (*e).into()).collect(),
            );
        }
        (id.into(), Vec::new())
    }

    fn effort_rank(word: &str) -> Option<usize> {
        EFFORT_WORDS.iter().position(|(known, _, _)| *known == word)
    }

    fn agy_effort_label(word: &str) -> &'static str {
        EFFORT_WORDS
            .iter()
            .find(|(known, _, _)| *known == word)
            .map_or("High", |(_, _, agy)| *agy)
    }

    fn clamp_effort_label(requested: &str, supported: &[String]) -> &'static str {
        let wanted = if requested.is_empty() {
            "high"
        } else {
            requested
        };
        if supported.is_empty() || supported.iter().any(|e| e == wanted) {
            return Self::agy_effort_label(wanted);
        }
        if let Some(wanted_rank) = Self::effort_rank(wanted) {
            if let Some(clamped) = supported
                .iter()
                .filter_map(|e| Self::effort_rank(e).map(|rank| (rank, e.as_str())))
                .filter(|(rank, _)| *rank <= wanted_rank)
                .max_by_key(|(rank, _)| *rank)
                .map(|(_, word)| word)
            {
                return Self::agy_effort_label(clamped);
            }
        }
        if supported.iter().any(|e| e == "high") {
            return "High";
        }
        supported
            .iter()
            .filter_map(|e| Self::effort_rank(e).map(|rank| (rank, e.as_str())))
            .max_by_key(|(rank, _)| *rank)
            .map_or("High", |(_, word)| Self::agy_effort_label(word))
    }

    pub fn flags(&self, model: &str, effort: &str, executor: &str) -> ModelFlags {
        let (model, effort) = self.kept(model, effort);
        if let Some(orch) = ORCHESTRATORS.iter().find(|one| one.id == model) {
            let requested = if effort.is_empty() {
                "high"
            } else if orch.efforts.iter().any(|one| *one == effort) {
                effort.as_str()
            } else {
                "high"
            };
            let chosen_exec = self.kept_executor(&model, executor);
            let exec_id = if chosen_exec.is_empty() {
                orch.default_executor_id
            } else {
                chosen_exec.as_str()
            };
            let (planner_name, planner_efforts) = self.display_and_efforts(orch.planner_id);
            let (executor_name, executor_efforts) = self.display_and_efforts(exec_id);
            let planner_label = Self::clamp_effort_label(requested, &planner_efforts);
            let executor_label = Self::clamp_effort_label(requested, &executor_efforts);
            return ModelFlags {
                model: orch.id.into(),
                effort: String::new(),
                orchestrator: Some(json!({
                    "planner": format!("{planner_name} ({planner_label})"),
                    "executor": format!("{executor_name} ({executor_label})"),
                })),
            };
        }
        ModelFlags {
            model,
            effort,
            orchestrator: None,
        }
    }

    pub fn list(&self) -> &[Model] {
        &self.models
    }

    pub fn model_choices(&self) -> Vec<(String, String)> {
        self.models
            .iter()
            .map(|model| (model.id.clone(), model.name.clone()))
            .collect()
    }

    pub fn effort_choices(&self) -> Vec<(String, String)> {
        let present = self.all_efforts();
        EFFORT_WORDS
            .iter()
            .filter(|(word, _, _)| present.contains(word))
            .map(|(word, label, _)| ((*word).into(), (*label).into()))
            .collect()
    }

    pub fn effort_choices_for(&self, model: &str) -> Vec<(String, String)> {
        let Some(found) = self.models.iter().find(|one| one.id == model) else {
            return self.effort_choices();
        };
        EFFORT_WORDS
            .iter()
            .filter(|(word, _, _)| found.efforts.iter().any(|effort| effort == word))
            .map(|(word, label, _)| ((*word).into(), (*label).into()))
            .collect()
    }

    fn all_efforts(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for model in &self.models {
            for effort in &model.efforts {
                if !out.iter().any(|seen| *seen == effort) {
                    out.push(effort.as_str());
                }
            }
        }
        out
    }

    pub fn any_accepts_model(state_dir: &StateDir, value: &str) -> bool {
        if value.is_empty() || value == "default" {
            return true;
        }
        Cli::ALL.into_iter().any(|cli| {
            Self::of(cli, state_dir)
                .models
                .iter()
                .any(|m| m.id == value)
        })
    }

    pub fn any_accepts_effort(state_dir: &StateDir, value: &str) -> bool {
        if value.is_empty() || value == "default" {
            return true;
        }
        Cli::ALL
            .into_iter()
            .any(|cli| Self::of(cli, state_dir).all_efforts().contains(&value))
    }

    pub fn label_of_effort(value: &str) -> Option<&'static str> {
        if value == "default" {
            return Some("Default");
        }
        EFFORT_WORDS
            .iter()
            .find(|(word, _, _)| *word == value)
            .map(|(_, label, _)| *label)
    }
}
