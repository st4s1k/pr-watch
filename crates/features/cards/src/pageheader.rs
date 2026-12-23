use prw_answers::background::BackgroundState;
use prw_answers::errors::Summary;
use prw_answers::watcher::{WatcherHealth, WatcherState};
use prw_core::cli::sourcewords::SourceWords;
use prw_settings::file::{AutoReview, ConfigProblem};
use serde_json::{json, Value};

use crate::github::GithubIssue;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoRebase {
    pub on: bool,
    pub running: Vec<String>,
}

impl AutoRebase {
    pub fn json(&self) -> Value {
        json!({
            "on": self.on,
            "running": self.running,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderNote {
    pub other: String,
    pub default: String,
}

impl ProviderNote {
    pub fn json(&self) -> Value {
        json!({
            "other": self.other,
            "default": self.default,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProvidersState {
    pub both: bool,
    pub note: Option<ProviderNote>,
    pub cli_source: SourceWords,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageHeader {
    pub configured: bool,
    pub loading: bool,
    pub config_problem: Option<ConfigProblem>,
    pub github: Option<GithubIssue>,
    pub watcher: WatcherState,
    pub health: WatcherHealth,
    pub auto_review: AutoReview,
    pub background: BackgroundState,
    pub auto_rebase: AutoRebase,
    pub errors: Option<Summary>,
    pub providers: ProvidersState,
    pub plus_migration: bool,
}

impl PageHeader {
    pub fn write_into(&self, whole: &mut Value) {
        whole["configured"] = json!(self.configured);
        whole["loading"] = json!(self.loading);
        whole["configProblem"] = self
            .config_problem
            .as_ref()
            .map_or(Value::Null, ConfigProblem::json);
        whole["github"] = self.github.as_ref().map_or(Value::Null, GithubIssue::json);
        whole["watcher"] = self.watcher.json();
        whole["health"] = self.health.json();
        whole["autoReview"] = self.auto_review.json();
        whole["background"] = self.background.json();
        whole["autoRebase"] = self.auto_rebase.json();
        if let Some(errors) = &self.errors {
            whole["errors"] = json!(errors);
        }
        whole["bothProviders"] = json!(self.providers.both);
        whole["providerNote"] = self
            .providers
            .note
            .as_ref()
            .map_or(Value::Null, ProviderNote::json);
        whole["cliSource"] = json!(self.providers.cli_source);
        whole["plusMigration"] = json!(self.plus_migration);
    }

    #[cfg(test)]
    pub(crate) fn calm() -> Self {
        Self {
            configured: true,
            watcher: WatcherState {
                interval: 60,
                notify: true,
                ..WatcherState::default()
            },
            health: WatcherHealth {
                level: prw_answers::panel::PanelTone::Green,
                kind: prw_answers::watcher::HealthKind::Ok,
                text: "OK".into(),
                since: None,
                detail: String::new(),
            },
            auto_review: AutoReview {
                enabled: true,
                hours: prw_settings::file::AutoReviewHours {
                    on: false,
                    active: true,
                    text: "always".into(),
                    from: "08:00".into(),
                    to: "19:00".into(),
                    after_every: 3600,
                },
                ..AutoReview::default()
            },
            background: BackgroundState {
                active: true,
                asks: true,
                at_once: prw_answers::background::BackgroundAtOnce { prs: 1, mine: 1 },
                at_once_most: 8,
                ..BackgroundState::default()
            },
            ..Self::default()
        }
    }
}
