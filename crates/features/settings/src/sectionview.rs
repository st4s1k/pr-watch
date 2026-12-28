use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::session::Kind as SessionKind;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::defaults::Defaults;
use crate::file::ConfigFile;
use crate::intervals::Intervals;
use crate::table::{Kind, Part, Setting, SETTINGS};

const OWN_SCREEN: [&str; 2] = ["accounts", "usage"];
const CLAUDE_ONLY_ROWS: [&str; 4] = [
    "Show waiting PRs when you start Claude",
    "Ticket-workflow skill",
    "Permission rules",
    "Start in my session",
];
const AGY_ONLY_ROWS: [&str; 1] = ["Use Google AI credits when quota runs out"];

pub struct SectionView<'a> {
    state_dir: &'a StateDir,
}

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    key.split('.').fold(value, |value, name| &value[name])
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl<'a> SectionView<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub fn answer_found(&self, jira: bool, statuses: &[String], find: &str) -> Value {
        let (stamp, raw) = ConfigFile::of(self.state_dir).read_or_empty_stamped();
        let defaults = Defaults::page();
        let settings = Settings::from(raw.clone());
        let used = Providers::new(self.state_dir).used_clis();
        let agy_available = used.contains(&Cli::Agy) || Cli::Agy.program().is_ok();
        let find = find.trim();
        let mut sections: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for setting in SETTINGS.iter().filter(|s| {
            Self::shown(s, jira, &used, agy_available) && (find.is_empty() || s.matches(find))
        }) {
            let one = self.setting(setting, &raw, &defaults, statuses, &settings);
            sections.entry(setting.section).or_default().push(one);
        }
        json!({
            "stamp": stamp,
            "sections": sections,
            "models": {
                "claude": Models::claude(),
                "agy": Models::of(Cli::Agy, self.state_dir),
            }
        })
    }

    fn shown(setting: &Setting, jira: bool, used: &[Cli], agy_available: bool) -> bool {
        !OWN_SCREEN.contains(&setting.section)
            && (cfg!(feature = "plus") || !setting.is_plus())
            && (jira || !setting.jira)
            && (used.contains(&Cli::Claude) || !CLAUDE_ONLY_ROWS.contains(&setting.name))
            && (agy_available || !AGY_ONLY_ROWS.contains(&setting.name))
            && setting.parts.iter().all(|part| part.kind.in_window())
    }

    fn setting(
        &self,
        setting: &Setting,
        raw: &Value,
        defaults: &Value,
        statuses: &[String],
        settings: &Settings,
    ) -> Value {
        let parts: Vec<Value> = setting
            .parts
            .iter()
            .filter_map(|part| self.part(part, raw, defaults, statuses, settings))
            .collect();
        json!({
            "name": setting.name, "help": setting.help, "more": setting.more,
            "advanced": setting.advanced, "fold": setting.fold, "group": setting.group,
            "parts": parts,
        })
    }

    fn model_row(key: &str) -> Option<&str> {
        let rest = key.strip_prefix("auto_review.models.")?;
        rest.strip_suffix(".model")
            .or_else(|| rest.strip_suffix(".effort"))
            .or_else(|| rest.strip_suffix(".executor"))
    }

    fn part(
        &self,
        part: &Part,
        raw: &Value,
        defaults: &Value,
        statuses: &[String],
        settings: &Settings,
    ) -> Option<Value> {
        let saved = at(raw, part.key);
        let default = at(defaults, part.key);
        let live = part.gate.is_empty() || Self::value_of(part.gate, raw, defaults) == "true";
        if matches!(part.kind, Kind::Model | Kind::Effort | Kind::Executor) {
            let row = Self::model_row(part.key).unwrap_or("");
            let row_cli =
                Pick::for_state(self.state_dir, settings, SessionKind::of_model_row(row)).cli;
            let models = Models::of(row_cli, self.state_dir);
            let saved_row = settings.model_of(row_cli, row);
            let row_default = row_cli.provider().info().default_for(row);
            let model_choices = models.model_choices();
            let active_model = if model_choices.iter().any(|(id, _)| id == &saved_row.name) {
                saved_row.name.as_str()
            } else {
                row_default.model
            };
            let (raw_choices, picked, fallback) = if matches!(part.kind, Kind::Model) {
                (model_choices, saved_row.name, row_default.model)
            } else if matches!(part.kind, Kind::Effort) {
                (
                    models.effort_choices_for(active_model),
                    saved_row.effort,
                    row_default.effort,
                )
            } else {
                if !models.has_orchestrator(active_model) {
                    return None;
                }
                let fallback =
                    Models::default_executor_for(active_model).unwrap_or(Models::DEFAULT_EXECUTOR);
                (models.executor_choices(), saved_row.executor, fallback)
            };
            let value = if raw_choices.iter().any(|(id, _)| id == &picked) {
                picked
            } else {
                fallback.to_string()
            };
            let choices: Vec<Value> = raw_choices
                .into_iter()
                .map(|(id, label)| json!([id, label]))
                .collect();
            return Some(json!({
                "key": part.key, "label": part.label, "kind": "pick", "value": value, "default": fallback,
                "live": live, "choices": choices,
            }));
        }
        let value = Self::value(part, saved, default);
        let (kind, choices) = match part.kind {
            Kind::Switch => ("switch", vec![]),
            Kind::Text => ("text", vec![]),
            Kind::Number => ("number", vec![]),
            Kind::Clock => ("clock", vec![]),
            Kind::Pick(choices) => ("pick", Self::pairs(choices)),
            Kind::Time(name) => ("time", Self::times(name, &value)),
            Kind::Status(none) => ("pick", Self::statuses(none, &value, statuses)),
            Kind::Repos => ("repos", vec![]),
            Kind::Rules => ("rules", vec![]),
            Kind::ProviderRules => ("provider_rules", vec![]),
            Kind::Groups => ("groups", vec![]),
            Kind::Tool(_) => ("tool", vec![]),
            Kind::Look | Kind::Action(_) | Kind::Model | Kind::Effort | Kind::Executor => {
                ("", vec![])
            }
        };
        let default_hint = if matches!(part.kind, Kind::Number)
            && default.is_null()
            && crate::fields::field(part.key)
                .is_some_and(|f| matches!(f.test, crate::fields::Test::Number { off: true, .. }))
        {
            "no limit".to_string()
        } else {
            text_of(default)
        };
        Some(json!({
            "key": part.key, "label": part.label, "kind": kind, "value": value, "default": default_hint,
            "live": live, "choices": choices,
        }))
    }

    fn statuses(none: &str, value: &str, names: &[String]) -> Vec<Value> {
        let mut all: Vec<Value> = Some(none)
            .filter(|none| !none.is_empty())
            .map(|none| json!(["—", none]))
            .into_iter()
            .collect();
        all.extend(names.iter().map(|name| json!([name, name])));
        if value != "—" && !names.iter().any(|name| name == value) {
            let words = if names.is_empty() {
                value.to_string()
            } else {
                format!("{value} · gone")
            };
            all.push(json!([value, words]));
        }
        all
    }

    fn value(part: &Part, saved: &Value, default: &Value) -> String {
        match part.kind {
            Kind::Switch => {
                let on = if Defaults::empty(saved) {
                    Defaults::truthy(default)
                } else {
                    Defaults::truthy(saved)
                };
                on.to_string()
            }
            Kind::Time(_) | Kind::Status(_) if Defaults::empty(saved) => Some(text_of(default))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| {
                    if matches!(part.kind, Kind::Status(_)) {
                        "—"
                    } else {
                        "0"
                    }
                    .into()
                }),
            Kind::Pick(choices) if Defaults::empty(saved) => Some(text_of(default))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| choices.first().map_or(String::new(), |c| c.0.to_string())),
            Kind::Model | Kind::Effort | Kind::Executor if Defaults::empty(saved) => {
                "default".into()
            }
            Kind::ProviderRules => {
                let rules = prw_core::cli::savedrule::SavedRule::list(saved);
                serde_json::to_string(&rules).unwrap_or_else(|_| "[]".into())
            }
            Kind::Repos | Kind::Rules | Kind::Groups | Kind::Tool(_) => String::new(),
            Kind::Text
            | Kind::Number
            | Kind::Time(_)
            | Kind::Status(_)
            | Kind::Look
            | Kind::Clock
            | Kind::Pick(_)
            | Kind::Model
            | Kind::Effort
            | Kind::Executor
            | Kind::Action(_) => text_of(saved),
        }
    }

    fn value_of(key: &str, raw: &Value, defaults: &Value) -> String {
        SETTINGS
            .iter()
            .flat_map(|setting| setting.parts)
            .find(|part| part.key == key)
            .map(|part| Self::value(part, at(raw, key), at(defaults, key)))
            .unwrap_or_default()
    }

    fn pairs(choices: &[(&str, &str)]) -> Vec<Value> {
        choices.iter().map(|(v, l)| json!([v, l])).collect()
    }

    fn times(kind: &str, value: &str) -> Vec<Value> {
        let mut all: Vec<Value> = Intervals::presets(kind)
            .iter()
            .map(|one| json!([one.secs.to_string(), one.label]))
            .collect();
        if let Ok(seconds) = value.parse::<i64>() {
            if !Intervals::presets(kind)
                .iter()
                .any(|one| one.secs == seconds)
            {
                all.push(json!([value, Intervals::say(kind, seconds)]));
            }
        }
        all
    }
}

#[cfg(test)]
#[path = "tests/sectionview.rs"]
mod tests;
