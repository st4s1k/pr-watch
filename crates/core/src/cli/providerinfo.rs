use std::path::{Path, PathBuf};

use super::modeldefault::ModelDefault;
use super::Cli;

pub struct ProviderInfo {
    pub id: Cli,
    pub word: &'static str,
    pub name: &'static str,
    pub sign_in_command: &'static [&'static str],
    pub logged_out_error: &'static str,
    pub probe_url: Option<&'static str>,
    pub probe_env: &'static [&'static str],
    pub login_probe_args: &'static [&'static str],
    pub needs_session_folder: bool,
    pub guard_reads_session_agents: bool,
    pub guard_allows_helper: bool,
    pub guard_allows_other: bool,
    pub guard_denies: &'static [&'static str],
    pub guard_web_denies: &'static [&'static str],
    pub refused_words: &'static str,
    pub session_skill_prefix: Option<&'static str>,
    pub has_skill_tool: bool,
    pub claude_model_rules: bool,
    pub defaults: &'static [(&'static str, ModelDefault)],
    pub fallback_default: ModelDefault,
    pub has_local_usage_hold: bool,
    pub log_source_suffix: &'static str,
    pub attribution_prefixes: &'static [&'static str],
    pub attribution_contains: &'static [&'static str],
    pub brain_rel: Option<&'static str>,
    pub brain_log_rel: Option<&'static str>,
    pub log_rel: Option<&'static str>,
    pub settings_rel: Option<&'static str>,
    pub unset_env: &'static [&'static str],
}

impl ProviderInfo {
    pub fn is_logged_out_error(&self, why: &str) -> bool {
        why == self.logged_out_error
    }

    pub fn needs_network_probe(&self) -> bool {
        self.probe_url.is_some()
    }

    pub fn guard_allows_helper(&self, orchestrator: bool) -> bool {
        self.guard_allows_helper || orchestrator
    }

    pub fn guard_denies(&self, allow_web: bool) -> Vec<String> {
        let mut out: Vec<String> = self.guard_denies.iter().map(|s| (*s).to_string()).collect();
        if !allow_web {
            out.extend(self.guard_web_denies.iter().map(|s| (*s).to_string()));
        }
        out
    }

    pub fn skill_name(&self, skill: &str) -> String {
        match self.session_skill_prefix {
            Some(prefix) if crate::paths::SESSION_ONLY.contains(&skill) => {
                format!("{prefix}{skill}")
            }
            _ => skill.to_string(),
        }
    }

    pub fn default_for(&self, row: &str) -> ModelDefault {
        self.defaults
            .iter()
            .find(|(key, _)| *key == row)
            .map_or(self.fallback_default, |(_, default)| *default)
    }

    pub fn log_source(&self, base: &str) -> String {
        format!("{base}{}", self.log_source_suffix)
    }

    pub fn is_attribution_line(&self, line: &str) -> bool {
        let low = line.to_lowercase();
        self.attribution_prefixes
            .iter()
            .any(|prefix| low.starts_with(prefix))
            || self
                .attribution_contains
                .iter()
                .any(|part| low.contains(part))
    }

    pub fn brain_dir_in(&self, home: &Path) -> Option<PathBuf> {
        self.brain_rel.map(|rel| home.join(rel))
    }

    pub fn brain_log_in(&self, brain: &Path, id: &str) -> Option<PathBuf> {
        if id.is_empty() {
            return None;
        }
        let rel = self.brain_log_rel?;
        let log = brain.join(id).join(rel);
        log.is_file().then_some(log)
    }

    pub fn log_dir_in(&self, home: &Path) -> Option<PathBuf> {
        self.log_rel.map(|rel| home.join(rel))
    }

    pub fn settings_file_in(&self, home: &Path) -> Option<PathBuf> {
        self.settings_rel.map(|rel| home.join(rel))
    }
}
