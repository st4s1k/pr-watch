use std::path::{Path, PathBuf};

use prw_types::conversationid::ConversationId;

use super::modeldefault::ModelDefault;
use super::Cli;

pub const FLAG_SESSION_FOLDER: u16 = 1 << 0;
pub const FLAG_GUARD_READS_AGENTS: u16 = 1 << 1;
pub const FLAG_GUARD_HELPER: u16 = 1 << 2;
pub const FLAG_GUARD_OTHER: u16 = 1 << 3;
pub const FLAG_SKILL_TOOL: u16 = 1 << 4;
pub const FLAG_CLAUDE_MODEL_RULES: u16 = 1 << 5;
pub const FLAG_LOCAL_USAGE_HOLD: u16 = 1 << 6;
pub const FLAG_GUARD_MCP: u16 = 1 << 7;
pub const FLAG_GUARD_REQUIRES_WHY: u16 = 1 << 8;
pub const FLAG_CONVERSATION_BINDS_FOLDER: u16 = 1 << 9;
pub const FLAG_SANDBOX: u16 = 1 << 10;

pub struct ProviderInfo {
    pub id: Cli,
    pub word: &'static str,
    pub name: &'static str,
    pub install_url: &'static str,
    pub sign_in_command: &'static [&'static str],
    pub sign_in_on_terminal: bool,
    pub logged_out_error: &'static str,
    pub probe_url: Option<&'static str>,
    pub probe_env: &'static [&'static str],
    pub login_probe_args: &'static [&'static str],
    pub flags: u16,
    pub guard_denies: &'static [&'static str],
    pub guard_web_denies: &'static [&'static str],
    pub refused_words: &'static str,
    pub session_skill_prefix: Option<&'static str>,
    pub defaults: &'static [(&'static str, ModelDefault)],
    pub fallback_default: ModelDefault,
    pub smallest: ModelDefault,
    pub log_source_suffix: &'static str,
    pub attribution_prefixes: &'static [&'static str],
    pub attribution_contains: &'static [&'static str],
    pub brain_rel: Option<&'static str>,
    pub brain_log_rel: Option<&'static str>,
    pub log_rel: Option<&'static str>,
    pub settings_rel: Option<&'static str>,
    pub unset_env: &'static [&'static str],
    pub opening: Option<&'static str>,
}

impl ProviderInfo {
    pub const fn needs_session_folder(&self) -> bool {
        self.flags & FLAG_SESSION_FOLDER != 0
    }

    pub const fn guard_reads_session_agents(&self) -> bool {
        self.flags & FLAG_GUARD_READS_AGENTS != 0
    }

    pub const fn guard_allows_helper(&self, orchestrator: bool) -> bool {
        (self.flags & FLAG_GUARD_HELPER != 0) || orchestrator
    }

    pub const fn guard_allows_other(&self) -> bool {
        self.flags & FLAG_GUARD_OTHER != 0
    }

    pub const fn has_skill_tool(&self) -> bool {
        self.flags & FLAG_SKILL_TOOL != 0
    }

    pub const fn claude_model_rules(&self) -> bool {
        self.flags & FLAG_CLAUDE_MODEL_RULES != 0
    }

    pub const fn has_local_usage_hold(&self) -> bool {
        self.flags & FLAG_LOCAL_USAGE_HOLD != 0
    }

    pub const fn guard_allows_mcp(&self) -> bool {
        self.flags & FLAG_GUARD_MCP != 0
    }

    pub const fn guard_requires_why(&self) -> bool {
        self.flags & FLAG_GUARD_REQUIRES_WHY != 0
    }

    pub const fn conversation_binds_folder(&self) -> bool {
        self.flags & FLAG_CONVERSATION_BINDS_FOLDER != 0
    }

    pub const fn supports_sandbox(&self) -> bool {
        self.flags & FLAG_SANDBOX != 0
    }

    pub fn is_logged_out_error(&self, why: &str) -> bool {
        why == self.logged_out_error
    }

    pub const fn needs_network_probe(&self) -> bool {
        self.probe_url.is_some()
    }

    pub fn guard_denies(&self, allow_web: bool) -> Vec<String> {
        let mut out: Vec<String> = self.guard_denies.iter().map(|s| (*s).to_string()).collect();
        if !allow_web {
            out.extend(self.guard_web_denies.iter().map(|s| (*s).to_string()));
        }
        out
    }

    pub fn refused_line(&self, binary: &str) -> String {
        self.refused_words.replace("{bin}", binary)
    }

    pub fn skill_name(&self, skill: &str) -> String {
        match self.session_skill_prefix {
            Some(prefix) if prw_types::paths::SESSION_ONLY.contains(&skill) => {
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

    pub fn brain_log_in(&self, brain: &Path, id: &ConversationId) -> Option<PathBuf> {
        self.brain_log_at(brain, id).filter(|log| log.is_file())
    }

    pub fn brain_log_at(&self, brain: &Path, id: &ConversationId) -> Option<PathBuf> {
        self.brain_log_rel
            .map(|rel| brain.join(id.as_str()).join(rel))
    }

    pub fn log_dir_in(&self, home: &Path) -> Option<PathBuf> {
        self.log_rel.map(|rel| home.join(rel))
    }

    pub fn settings_file_in(&self, home: &Path) -> Option<PathBuf> {
        self.settings_rel.map(|rel| home.join(rel))
    }
}
