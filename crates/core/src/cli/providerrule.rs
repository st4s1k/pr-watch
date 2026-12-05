use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Settings;
use crate::session::Kind;

use super::Cli;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderRule {
    pub repo: String,
    pub author: String,
    pub session: String,
    pub cli: String,
    pub model: String,
    pub effort: String,
}

impl ProviderRule {
    pub fn list(settings: &Settings) -> Vec<ProviderRule> {
        settings
            .setting("sessions")
            .get("provider_rules")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default()
    }

    pub fn is_any(value: &str) -> bool {
        let trimmed = value.trim();
        trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("any")
            || trimmed.eq_ignore_ascii_case("any repo")
            || trimmed.eq_ignore_ascii_case("any author")
            || trimmed.eq_ignore_ascii_case("any session")
    }

    pub fn normalized_target(&self) -> (String, String, String) {
        let norm = |s: &str| {
            if Self::is_any(s) {
                String::new()
            } else {
                s.trim().to_ascii_lowercase()
            }
        };
        (norm(&self.repo), norm(&self.author), norm(&self.session))
    }

    pub fn all_any(&self) -> bool {
        Self::is_any(&self.repo) && Self::is_any(&self.author) && Self::is_any(&self.session)
    }

    pub fn same_target(&self, other: &Self) -> bool {
        self.normalized_target() == other.normalized_target()
    }

    pub fn specificity(&self) -> (u8, u8, u8, u8) {
        let r = u8::from(!Self::is_any(&self.repo));
        let a = u8::from(!Self::is_any(&self.author));
        let s = u8::from(!Self::is_any(&self.session));
        (r + a + s, r, a, s)
    }

    pub fn matches(&self, settings: &Settings, repo: &str, author: &str, kind: Kind) -> bool {
        if !Self::is_any(&self.repo) {
            let wanted = self.repo.trim();
            let short = repo.rsplit('/').next().unwrap_or(repo);
            if !repo.eq_ignore_ascii_case(wanted) && !short.eq_ignore_ascii_case(wanted) {
                return false;
            }
        }
        if !Self::is_any(&self.author) {
            let wanted = self.author.trim();
            let exact = author.eq_ignore_ascii_case(wanted);
            let in_group =
                !author.is_empty() && Self::author_in_group(settings, repo, wanted, author);
            if !exact && !in_group {
                return false;
            }
        }
        if !Self::is_any(&self.session) {
            let wanted = self.session.trim();
            if !kind.word().eq_ignore_ascii_case(wanted) {
                return false;
            }
        }
        true
    }

    fn author_in_group(settings: &Settings, repo: &str, group: &str, author: &str) -> bool {
        if let Some((name, members)) = settings.reviewer_group(repo) {
            if name.eq_ignore_ascii_case(group)
                && members.iter().any(|m| m.eq_ignore_ascii_case(author))
            {
                return true;
            }
        }
        settings
            .setting("groups")
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(name, _)| name.eq_ignore_ascii_case(group))
            .filter_map(|(_, members)| members.as_array())
            .flatten()
            .filter_map(Value::as_str)
            .any(|login| login.eq_ignore_ascii_case(author))
    }

    pub fn provider(&self) -> Option<Cli> {
        Cli::parse(self.cli.trim())
    }

    pub fn why(&self, used_cli: Cli) -> String {
        let mut parts = Vec::new();
        if !Self::is_any(&self.repo) {
            parts.push(self.repo.trim().to_string());
        }
        if !Self::is_any(&self.author) {
            parts.push(self.author.trim().to_string());
        }
        if !Self::is_any(&self.session) {
            parts.push(self.session.trim().to_string());
        }
        let target = parts.join(" · ");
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
            if rule.all_any() {
                return Err((
                    idx,
                    "Pick a repo, an author or a session. A rule for any of all three is the default: change it above.".into(),
                ));
            }
            if let Some(first) = rules[..idx].iter().position(|prev| prev.same_target(rule)) {
                let (r, a, s) = rule.normalized_target();
                let desc = [
                    if r.is_empty() {
                        "any repo"
                    } else {
                        rule.repo.trim()
                    },
                    if a.is_empty() {
                        "any author"
                    } else {
                        rule.author.trim()
                    },
                    if s.is_empty() {
                        "any session"
                    } else {
                        rule.session.trim()
                    },
                ]
                .join(", ");
                return Err((
                    first,
                    format!(
                        "A rule for {desc} already exists. Change that one, or pick another repo, author or session."
                    ),
                ));
            }
        }
        Ok(())
    }
}
