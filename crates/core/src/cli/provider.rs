use std::path::{Path, PathBuf};

use crate::session::{AttachError, EnvError};
use crate::statedir::StateDir;

use super::launch::Launch;
use super::models::Models;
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
    fn refused_words(&self) -> &'static str;
    fn conversation_log(&self, folder: &Path, id: &str) -> Option<PathBuf>;
    fn skill_name(&self, skill: &str) -> String;
    fn has_skill_tool(&self) -> bool;
    fn claude_model_rules(&self) -> bool;
    fn models(&self, state: &StateDir) -> Models;
    fn default_model_label(&self) -> &'static str;
    fn show_session(&self, state: &StateDir, session_id: &str) -> Result<Option<i32>, AttachError>;
    fn has_local_usage_hold(&self) -> bool;
}
