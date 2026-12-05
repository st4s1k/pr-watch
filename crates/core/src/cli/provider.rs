use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::session::{AttachError, EnvError};
use crate::statedir::StateDir;
use crate::turn::Turn;
use crate::TurnError;

use super::guardverdict::GuardVerdict;
use super::launch::Launch;
use super::logentry::LogEntry;
use super::models::Models;
use super::providererror::ProviderError;
use super::tools::Tools;
use super::usagegroup::UsageGroup;
use super::Cli;

pub trait Provider: Sync {
    fn id(&self) -> Cli;
    fn word(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn sign_in_hint(&self) -> &'static str;
    fn program(&self) -> Result<PathBuf, EnvError>;
    fn signed_in(&self, state: &StateDir) -> Option<String>;
    fn is_logged_out_error(&self, why: &str) -> bool;
    fn needs_network_probe(&self) -> bool;
    fn trust(&self, folder: &Path) -> Result<(), EnvError>;
    fn command(&self, launch: &Launch) -> Vec<String>;
    fn new_session_id(&self) -> Result<String, EnvError>;
    fn needs_session_folder(&self) -> bool;
    fn guard_reads_session_agents(&self) -> bool;
    fn guard_command(&self, prw: &Path, limits: &Value) -> String;
    fn guard_session_id<'a>(&self, payload: &'a Value) -> Option<&'a str>;
    fn guard_allows_helper(&self, orchestrator: bool) -> bool;
    fn guard_allows_other(&self) -> bool;
    fn guard_denies(&self, allow_web: bool) -> Vec<String>;
    fn guard_reply(
        &self,
        outcome: Result<Result<GuardVerdict, String>, ()>,
    ) -> (u8, Option<String>, Option<String>);
    fn refused_words(&self) -> &'static str;
    fn parse_tool(&self, payload: &Value, cwd: PathBuf) -> Tools;
    fn conversation_log(&self, folder: &Path, id: &str) -> Option<PathBuf>;
    fn parse_log(&self, text: &str) -> Vec<LogEntry>;
    fn skill_name(&self, skill: &str) -> String;
    fn has_skill_tool(&self) -> bool;
    fn claude_model_rules(&self) -> bool;
    fn models(&self, state: &StateDir) -> Models;
    fn default_model_label(&self) -> &'static str;
    fn show_session(&self, state: &StateDir, session_id: &str) -> Result<Option<i32>, AttachError>;
    fn send_message(
        &self,
        conversation_id: &str,
        text: &str,
        terminal_fallback: &dyn Fn(&str) -> Result<(), ProviderError>,
    ) -> Result<(), ProviderError>;
    fn ask(&self, turn: &Turn) -> Result<String, TurnError>;
    fn has_local_usage_hold(&self) -> bool;
    fn usage_groups(&self, state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError>;
    fn is_plan_limit_error(&self, entry: &LogEntry, says_limit: bool) -> bool;
    fn is_limit_text(&self, text: &str) -> bool;
    fn log_source(&self, base: &str) -> String;
    fn log_includes_other_api_error(&self) -> bool;
    fn tool_output_roots(&self, cwd: &Path, session: Option<&str>) -> Vec<PathBuf>;
    fn scratchpad_roots(&self, cwd: &Path, session: Option<&str>) -> Vec<PathBuf>;
    fn is_own_tool_output(&self, resolved: &Path, session: Option<&str>) -> bool;
    fn is_own_scratchpad(&self, resolved: &Path, session: Option<&str>) -> bool;
    fn memory_folder(&self, start: &Path) -> Option<PathBuf>;
}
