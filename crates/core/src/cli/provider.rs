use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::session::{AttachError, EnvError};
use crate::statedir::StateDir;
use crate::turn::Turn;
use crate::TurnError;

use super::guardverdict::GuardVerdict;
use super::headless::Headless;
use super::launch::Launch;
use super::logentry::LogEntry;
use super::loginstatus::LoginStatus;
use super::modeldefault::ModelDefault;
use super::models::Models;
use super::providererror::ProviderError;
use super::stream::StreamEvent;
use super::tools::Tools;
use super::usagegroup::UsageGroup;
use super::Cli;

pub trait Provider: Sync {
    fn id(&self) -> Cli;
    fn word(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn sign_in_command(&self) -> &'static [&'static str];
    fn login_status(&self, state: &StateDir) -> LoginStatus;
    fn program(&self) -> Result<PathBuf, EnvError>;
    fn signed_in(&self, state: &StateDir) -> Option<String> {
        self.login_status(state).problem()
    }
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
    fn default_for(&self, row: &str) -> ModelDefault;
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
    fn headless_command(&self, headless: &Headless) -> Vec<String>;
    fn guard_hook_settings(&self, command: &str) -> String;
    fn parse_stream_line(&self, line: &str, parent: &str) -> Option<StreamEvent>;
    fn detect_payload(&self, payload: &Value) -> bool;
    fn hook_transcript_path<'a>(&self, payload: &'a Value) -> Option<&'a str>;
    fn hook_context_output(&self, event: &str, text: &str) -> Value;
    fn hook_tool_and_input<'a>(&self, payload: &'a Value) -> Option<(&'a str, &'a Value)>;
    fn login_probe_args(&self) -> Vec<String>;
    fn cloud_command(&self, program: &Path, task: &str) -> Option<Vec<String>>;
    fn interactive_command(&self, prompt: &str) -> Vec<String>;
    fn is_attribution_line(&self, line: &str) -> bool;
    fn brain_log_in(&self, brain: &Path, id: &str) -> Option<PathBuf>;
    fn brain_dir_in(&self, home: &Path) -> Option<PathBuf>;
    fn log_dir_in(&self, home: &Path) -> Option<PathBuf>;
    fn settings_file_in(&self, home: &Path) -> Option<PathBuf>;
    fn unset_env(&self) -> &'static [&'static str];
}
