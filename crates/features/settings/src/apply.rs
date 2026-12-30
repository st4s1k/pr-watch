use prw_answers::settings::ConfigSaveOutcome;
use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::providerrule::ProviderRule;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::session::Kind as SessionKind;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;

use serde_json::{json, Map, Value};
use std::borrow::Cow;

use crate::check::{asked_with_board, validate_with_board};
use crate::file::ConfigFile;
use crate::table::{Kind, Part};
use crate::usagekeys::UsageKey;
use crate::Error;

const TOP: [&str; 5] = [
    "groups",
    "default_reviewer_group",
    "rules",
    "reference_repos",
    "slack",
];

const REPO: [&str; 10] = [
    "name",
    "auto_review",
    "review_level",
    "auto_approve",
    "suggest_conflicts",
    "investigate_checks",
    "auto_rebase",
    "folder",
    "host",
    "reviewer_group",
];

pub const UNDO_BY: &str = "dashboard: Undo last save";

pub const READ_STARTS_WITH: [(&str, i64); 2] = [("stop_week", 90), ("stop_window", 90)];

pub struct Apply<'a> {
    state_dir: &'a StateDir,
    board: Option<&'a dyn TicketBoard>,
    base: Option<&'a Value>,
}

impl<'a> Apply<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self {
            state_dir,
            board: None,
            base: None,
        }
    }

    #[must_use]
    pub fn with_base(mut self, base: &'a Value) -> Self {
        self.base = Some(base);
        self
    }

    #[must_use]
    pub fn with_board(mut self, board: Option<&'a dyn TicketBoard>) -> Self {
        self.board = board;
        self
    }

    fn file(&self) -> ConfigFile<'a> {
        ConfigFile::of(self.state_dir)
    }

    fn read_turned_on(saved: Option<&Value>, clean: &mut Value) {
        let was_on = saved.is_some_and(|saved| saved["usage"]["read"] == json!(true));
        let none_set = ["mode", "stop_week", "stop_window"].iter().all(|key| {
            matches!(&clean["usage"][*key], Value::Null) || clean["usage"][*key] == json!("")
        });
        if was_on || clean["usage"]["read"] != json!(true) || !none_set {
            return;
        }
        for (key, value) in READ_STARTS_WITH {
            clean["usage"][key] = json!(value);
        }
    }

    fn error_map(errors: &Map<String, Value>) -> std::collections::BTreeMap<String, String> {
        errors
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
            .collect()
    }

    fn form_refused(why: &Error, config: Value) -> ConfigSaveOutcome {
        ConfigSaveOutcome {
            ok: false,
            errors: std::collections::BTreeMap::from([("_".into(), why.refusal())]),
            extra: std::collections::BTreeMap::from([("config".into(), config)]),
            ..ConfigSaveOutcome::default()
        }
    }

    fn key_refused(why: &Error) -> Value {
        json!({"ok": false, "errors": {"_": why.refusal()}})
    }

    pub fn apply_typed(
        &self,
        raw: &Value,
        check_only: bool,
        by: Option<&str>,
        git: Option<&dyn Git>,
        account: Result<&dyn GitHost, &str>,
    ) -> ConfigSaveOutcome {
        self.run_typed(raw, check_only, by, git, Some(account))
    }

    pub fn keep_typed(&self, raw: &Value, by: &str, git: Option<&dyn Git>) -> ConfigSaveOutcome {
        self.run_typed(raw, false, Some(by), git, None)
    }

    fn run_typed(
        &self,
        raw: &Value,
        check_only: bool,
        by: Option<&str>,
        git: Option<&dyn Git>,
        account: Option<Result<&dyn GitHost, &str>>,
    ) -> ConfigSaveOutcome {
        let kept = match self.file().read_raw() {
            Ok(kept) => kept,
            Err(_) if by == Some(UNDO_BY) => None,
            Err(why) => return Self::form_refused(&why, raw.clone()),
        };
        let saved = self.base.cloned().or(kept);
        let raw = &match saved.as_ref().filter(|_| by != Some(UNDO_BY)) {
            Some(saved) => Self::omitted(saved, raw),
            None => raw.clone(),
        };
        let (found, mut clean) = if let Some(account) = account {
            asked_with_board(raw, git, account, self.board)
        } else {
            let (errors, clean) = validate_with_board(raw, git, None, self.board);
            (
                crate::github::Asked {
                    errors,
                    notes: Map::new(),
                },
                clean,
            )
        };
        let (errors, notes) = (found.errors, found.notes);
        if !errors.is_empty() || check_only {
            return ConfigSaveOutcome {
                ok: errors.is_empty(),
                errors: Self::error_map(&errors),
                extra: std::collections::BTreeMap::from([
                    ("notes".into(), Value::Object(notes)),
                    ("config".into(), clean),
                ]),
                ..ConfigSaveOutcome::default()
            };
        }
        let phone_on = saved
            .as_ref()
            .is_some_and(|saved| saved["phone_access"] == json!(true));
        Self::read_turned_on(saved.as_ref(), &mut clean);
        clean["phone_access"] = json!(phone_on);
        let who = by.unwrap_or("dashboard: Settings");
        let saved_by = if by == Some(UNDO_BY) {
            self.file().save(&clean, true, who)
        } else {
            self.file().save_merged(saved.as_ref(), &clean, true, who)
        };
        if let Err(why) = saved_by {
            return Self::form_refused(&why, clean);
        }
        ConfigSaveOutcome {
            ok: true,
            errors: std::collections::BTreeMap::new(),
            extra: std::collections::BTreeMap::from([
                ("notes".into(), Value::Object(notes)),
                (
                    "config".into(),
                    json!(self.file().read_raw().ok().flatten()),
                ),
            ]),
            ..ConfigSaveOutcome::default()
        }
    }

    pub fn set(&self, key: &str, value: &Value, by: &str) -> Value {
        if let Some(usage) = UsageKey::of(key) {
            return self.set_usage(key, usage, value, by);
        }
        let rule = crate::fields::field(key);
        let part = crate::table::editable(key);
        if rule.is_none() && part.is_none() && key != "jira_team" {
            return json!({"ok": false, "errors": {key: "not a setting"}});
        }
        if let Some(part) = part.filter(|_| rule.is_none()) {
            let typed = value.as_str().map(str::trim).unwrap_or_default();
            if key == "tickets_dir" && !typed.is_empty() && !crate::check::creatable(typed) {
                return json!({"ok": false, "errors": {key: "cannot be created here"}});
            }
            return self.set_part(key, part, value, by);
        }
        if let Err(why) = self.file().read_raw() {
            return Self::key_refused(&why);
        }
        let normalized;
        let value = if key == "jira_site" {
            if let Some(text) = value.as_str() {
                normalized = json!(text.trim().trim_end_matches('/'));
                &normalized
            } else {
                value
            }
        } else {
            value
        };
        if let Some(rule) = rule {
            if let Some(problem) = crate::fields::broken(rule, value) {
                return json!({"ok": false, "errors": {key: problem}});
            }
        } else if !value.is_string() && !value.is_null() {
            return json!({"ok": false, "errors": {key: "must be text"}});
        }
        let path: Vec<&str> = key.split('.').collect();
        let kept = if value.as_str().is_some_and(|text| text.trim().is_empty()) || value.is_null() {
            Value::Null
        } else {
            match rule.map(|r| &r.test) {
                Some(crate::fields::Test::Number { .. }) => {
                    crate::fields::whole(value).map_or_else(|| value.clone(), |n| json!(n))
                }
                _ => match value.as_str() {
                    Some(text) => json!(text.trim()),
                    None => value.clone(),
                },
            }
        };
        self.written(by, |merged| Self::put_or_remove(merged, &path, kept))
    }

    fn put_or_remove(merged: &mut Value, path: &[&str], kept: Value) {
        if kept.is_null() {
            Self::remove(merged, path);
        } else {
            ConfigFile::put(merged, path, kept);
        }
    }

    fn set_part(&self, key: &str, part: &Part, value: &Value, by: &str) -> Value {
        let raw = match self.file().open() {
            Ok(raw) => raw,
            Err(why) => return Self::key_refused(&why),
        };
        if matches!(part.kind, Kind::Model | Kind::Effort | Kind::Executor) {
            if let Some((row, field)) = key
                .strip_prefix("auto_review.models.")
                .and_then(|rest| rest.rsplit_once('.'))
            {
                let settings = Settings::from(ConfigFile::moved(&raw));
                let row_cli =
                    Pick::for_state(self.state_dir, &settings, SessionKind::of_model_row(row)).cli;
                let kept = match self.typed_model(part.kind, row_cli, row, &settings, value) {
                    Ok(kept) => kept,
                    Err(rule) => return json!({"ok": false, "errors": {key: rule}}),
                };
                let clear_executor = matches!(part.kind, Kind::Model) && {
                    let next_model = kept
                        .as_str()
                        .unwrap_or_else(|| row_cli.provider().info().default_for(row).model);
                    !Models::is_orchestrator(next_model)
                };
                let path = ["auto_review", "models", row_cli.word(), row, field];
                let exec_path = ["auto_review", "models", row_cli.word(), row, "executor"];
                return self.written(by, |merged| {
                    *merged = ConfigFile::moved(merged);
                    Self::put_or_remove(merged, &path, kept);
                    if clear_executor {
                        Self::remove(merged, &exec_path);
                    }
                });
            }
        }
        let kept = if key == "slack.channels" {
            match Self::typed_channels(value) {
                Ok(kept) => kept,
                Err(rule) => return json!({"ok": false, "errors": {key: rule}}),
            }
        } else {
            match self.typed(part.kind, value) {
                Ok(kept) => kept,
                Err(rule) => return json!({"ok": false, "errors": {key: rule}}),
            }
        };
        let path: Vec<&str> = key.split('.').collect();
        self.written(by, |merged| {
            *merged = ConfigFile::moved(merged);
            Self::put_or_remove(merged, &path, kept);
        })
    }

    fn typed_model(
        &self,
        kind: Kind,
        cli: prw_core::cli::Cli,
        row: &str,
        settings: &Settings,
        value: &Value,
    ) -> Result<Value, Cow<'static, str>> {
        let text = match value {
            Value::Null => String::new(),
            Value::String(text) => text.trim().to_string(),
            Value::Bool(on) => on.to_string(),
            other => other.to_string(),
        };
        if text.is_empty() {
            return Ok(Value::Null);
        }
        let models = Models::of(cli, self.state_dir);
        let model_choices = models.model_choices();
        if matches!(kind, Kind::Model) && !model_choices.iter().any(|(id, _)| id == &text) {
            return Err("a model from the list".into());
        }
        if matches!(kind, Kind::Effort) {
            let saved_row = settings.model_of(cli, row);
            let active_model = if model_choices.iter().any(|(id, _)| id == &saved_row.name) {
                saved_row.name.as_str()
            } else {
                cli.provider().info().default_for(row).model
            };
            if !models
                .effort_choices_for(active_model)
                .iter()
                .any(|(id, _)| id == &text)
            {
                return Err("an effort from the list".into());
            }
        }
        if matches!(kind, Kind::Executor)
            && (!models.has_any_orchestrator()
                || !models.executor_choices().iter().any(|(id, _)| id == &text))
        {
            return Err("an executor from the list".into());
        }
        Ok(json!(text))
    }

    fn typed(&self, kind: Kind, value: &Value) -> Result<Value, Cow<'static, str>> {
        if matches!(kind, Kind::ProviderRules) {
            return Self::typed_provider_rules(value);
        }
        let text = match value {
            Value::Null => String::new(),
            Value::String(text) => text.trim().to_string(),
            Value::Bool(on) => on.to_string(),
            other => other.to_string(),
        };
        if text.is_empty() {
            return Ok(Value::Null);
        }
        match kind {
            Kind::Switch => match text.as_str() {
                "true" | "on" => Ok(json!(true)),
                "false" | "off" => Ok(json!(false)),
                _ => Err("on or off".into()),
            },
            Kind::Pick(choices) if !choices.iter().any(|(kept, _)| *kept == text) => {
                let names: Vec<&str> = choices.iter().map(|(kept, _)| *kept).collect();
                Err(Cow::Owned(match names.split_last() {
                    Some((last, rest)) if !rest.is_empty() => {
                        format!("one of {} or {last}", rest.join(", "))
                    }
                    _ => format!("one of {}", names.join(", ")),
                }))
            }
            Kind::Model if !Models::any_accepts_model(self.state_dir, &text) => {
                Err("a model from the list".into())
            }
            Kind::Effort if !Models::any_accepts_effort(self.state_dir, &text) => {
                Err("an effort from the list".into())
            }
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
            | Kind::Groups
            | Kind::Repos
            | Kind::Action(_)
            | Kind::Rules
            | Kind::ProviderRules
            | Kind::Tool(_) => Ok(json!(text)),
        }
    }

    fn typed_provider_rules(value: &Value) -> Result<Value, Cow<'static, str>> {
        let rules: Vec<ProviderRule> = match value {
            Value::Null => Vec::new(),
            Value::String(text) if text.trim().is_empty() => Vec::new(),
            Value::String(text) => serde_json::from_str(text.trim())
                .map_err(|_| Cow::Borrowed("a JSON list of provider rules"))?,
            Value::Array(_) => serde_json::from_value(value.clone())
                .map_err(|_| Cow::Borrowed("a JSON list of provider rules"))?,
            _ => return Err(Cow::Borrowed("a JSON list of provider rules")),
        };
        if rules.iter().any(|rule| rule.provider().is_none()) {
            return Err(Cow::Borrowed("each rule must name a provider"));
        }
        if let Err((_, message)) = ProviderRule::validate(&rules) {
            return Err(Cow::Owned(message));
        }
        serde_json::to_value(&rules).map_err(|_| Cow::Borrowed("a JSON list of provider rules"))
    }

    fn typed_channels(value: &Value) -> Result<Value, Cow<'static, str>> {
        let mut raw_items: Vec<String> = Vec::new();
        match value {
            Value::Null => return Ok(Value::Null),
            Value::String(text) => {
                for entry in text.split([',', '\n']) {
                    raw_items.push(entry.to_string());
                }
            }
            Value::Array(items) => {
                for item in items {
                    let Some(text) = item.as_str() else {
                        return Err(Cow::Borrowed("a list of Slack channels"));
                    };
                    raw_items.push(text.to_string());
                }
            }
            _ => return Err(Cow::Borrowed("a list of Slack channels")),
        }
        let mut out: Vec<String> = Vec::new();
        for entry in raw_items {
            let trimmed = entry.trim();
            let clean = trimmed.strip_prefix('#').unwrap_or(trimmed).trim();
            if !clean.is_empty() && !out.iter().any(|one| one == clean) {
                out.push(clean.to_string());
            }
        }
        if out.is_empty() {
            Ok(Value::Null)
        } else {
            Ok(json!(out))
        }
    }

    fn set_usage(&self, key: &str, usage: &UsageKey, value: &Value, by: &str) -> Value {
        if let Err(why) = self.file().read_raw() {
            return Self::key_refused(&why);
        }
        let kept = match usage.value(value) {
            Ok(kept) => kept,
            Err(rule) => return json!({"ok": false, "errors": {key: rule}}),
        };
        let path = ["usage", usage.name];
        self.written(by, |merged| {
            let saved = merged.clone();
            Self::put_or_remove(merged, &path, kept);
            if usage.name == "spend_at" {
                Self::remove(merged, &["usage", "spend_end"]);
            }
            Self::read_turned_on(Some(&saved), merged);
        })
    }

    fn written(&self, by: &str, change: impl FnOnce(&mut Value)) -> Value {
        let saved = self.file().edit(true, by, |merged| {
            change(merged);
            Ok((true, ()))
        });
        if let Err(why) = saved {
            return Self::key_refused(&why);
        }
        json!({"ok": true, "errors": {}, "config": self.file().read_raw().ok().flatten()})
    }

    fn remove(raw: &mut Value, path: &[&str]) {
        ConfigFile::remove(raw, path);
    }

    fn fill(form: &mut Map<String, Value>, saved: &Value, keys: &[&str]) {
        for key in keys {
            if let (false, Some(value)) = (form.contains_key(*key), saved.get(*key)) {
                form.insert((*key).to_string(), value.clone());
            }
        }
    }

    fn omitted(saved: &Value, form: &Value) -> Value {
        let mut kept = form.clone();
        let Some(top) = kept.as_object_mut() else {
            return kept;
        };
        Self::fill(top, saved, &TOP);
        let before = saved["repos"].as_array().cloned().unwrap_or_default();
        for entry in top
            .get_mut("repos")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let Some(own) = entry.as_object_mut() else {
                continue;
            };
            let was = before.iter().find(|one| one["repo"] == own["repo"]);
            if let Some(was) = was {
                Self::fill(own, was, &REPO);
                if !own.contains_key("me") && was.get("me").is_some() {
                    own.insert("me".into(), was["me"].clone());
                }
            }
        }
        kept
    }

    pub fn persist_first_cli(&self, word: &str) {
        let unset = Settings::of(self.state_dir)
            .setting("sessions")
            .get("cli")
            .and_then(Value::as_str)
            .and_then(prw_core::cli::Cli::parse)
            .is_none();
        if unset && prw_core::cli::Cli::parse(word).is_some() {
            let saved = self.set("sessions.cli", &json!(word), "first signed-in provider");
            if saved["ok"] != true {
                prw_core::log::OrLog::or_log(Err::<(), _>(&saved), "first signed-in provider");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/apply.rs"]
mod tests;
