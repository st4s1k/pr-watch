use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Settings;
use crate::session::Kind;

use super::savedrule::SavedRule;
use super::Cli;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderRule {
    pub session: String,
    pub cli: String,
    pub model: String,
    pub effort: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub executor: String,
}

impl ProviderRule {
    pub fn list(settings: &Settings) -> Vec<ProviderRule> {
        Self::read(&settings.setting("sessions")["provider_rules"])
    }

    pub fn read(value: &Value) -> Vec<ProviderRule> {
        SavedRule::list(value)
            .into_iter()
            .filter_map(|rule| match rule {
                SavedRule::Readable(rule) => Some(rule),
                SavedRule::Unreadable(_) => None,
            })
            .collect()
    }

    pub fn kind(&self) -> Option<Kind> {
        let wanted = self.session.trim().to_ascii_lowercase();
        Kind::STARTED.into_iter().find(|kind| kind.word() == wanted)
    }

    pub fn matches(&self, kind: Kind) -> bool {
        self.kind() == Some(kind)
    }

    pub fn available_kinds(rules: &[ProviderRule]) -> Vec<Kind> {
        Kind::STARTED
            .into_iter()
            .filter(|kind| !rules.iter().any(|rule| rule.matches(*kind)))
            .collect()
    }

    pub fn choices_for(rules: &[ProviderRule], index: usize) -> Vec<Kind> {
        Kind::STARTED
            .into_iter()
            .filter(|kind| {
                !rules
                    .iter()
                    .enumerate()
                    .any(|(other, rule)| other != index && rule.matches(*kind))
            })
            .collect()
    }

    pub fn provider(&self) -> Option<Cli> {
        Cli::parse(self.cli.trim())
    }

    pub fn why(&self, used_cli: Cli) -> String {
        let target = self.kind().map_or(self.session.trim(), |kind| kind.label());
        if self.model.trim().is_empty() {
            format!("{} · by a rule for {target}", used_cli.name())
        } else {
            format!(
                "{} · {}, by a rule for {target}",
                used_cli.name(),
                self.model.trim()
            )
        }
    }

    pub fn validate(rules: &[ProviderRule]) -> Result<(), (usize, String)> {
        for (idx, rule) in rules.iter().enumerate() {
            let Some(kind) = rule.kind() else {
                return Err((idx, "Pick a session kind PR Watch starts.".into()));
            };
            if let Some(first) = rules[..idx].iter().position(|prev| prev.matches(kind)) {
                return Err((
                    first,
                    format!(
                        "A rule for {} already exists. Change that one, or pick another session kind.",
                        kind.label()
                    ),
                ));
            }
        }
        Ok(())
    }
}
