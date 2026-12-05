use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::computer::Computer;
use crate::process::{self, Failed};
use crate::programs;
use crate::session::{attach::Attach, env, AttachError, EnvError};
use crate::statedir::StateDir;

use super::launch::Launch;
use super::models::Models;
use super::provider::Provider;
use super::Cli;

const PLACES: [&str; 3] = [
    ".local/bin/claude",
    ".claude/local/claude",
    ".npm-global/bin/claude",
];
const LIMIT: Duration = Duration::from_secs(20);
const MISSING: &str = "claude is not installed";
const LOGGED_OUT: &str = "claude is not logged in";

pub struct Claude;

impl Claude {
    pub fn dir() -> Option<PathBuf> {
        std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| Computer::user_dir().map(|home| home.join(".claude")))
    }
}

impl Provider for Claude {
    fn id(&self) -> Cli {
        Cli::Claude
    }

    fn word(&self) -> &'static str {
        "claude"
    }

    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn sign_in_hint(&self) -> &'static str {
        "Run claude auth login in a terminal."
    }

    fn program(&self) -> Result<PathBuf, EnvError> {
        which::which("claude")
            .ok()
            .or_else(|| {
                if std::env::var_os("PRW_PLACES").is_some() {
                    return programs::find("claude");
                }
                let (home, brew) = (Computer::user_dir(), Path::new("/opt/homebrew/bin/claude"));
                home.into_iter()
                    .flat_map(|home| PLACES.map(|place| home.join(place)))
                    .chain(std::iter::once(brew.to_path_buf()))
                    .find(|place| place.is_file())
            })
            .ok_or(EnvError::NoClaude)
    }

    fn signed_in(&self, state: &StateDir) -> Option<String> {
        let Some(claude) = programs::find("claude") else {
            return Some(MISSING.into());
        };
        let mut command = Command::new(claude);
        env::quiet(&mut command)
            .args(["auth", "status"])
            .current_dir(state);
        match process::run(command, "claude", LIMIT) {
            Ok(reply) if reply.out.replace(' ', "").contains("\"loggedIn\":false") => {
                Some(LOGGED_OUT.into())
            }
            Ok(_) => None,
            Err(Failed::TimedOut) => Some("claude did not answer in time".into()),
            Err(Failed::Said(why)) => Some(why.split_whitespace().collect::<Vec<_>>().join(" ")),
        }
    }

    fn is_logged_out_error(&self, why: &str) -> bool {
        why == LOGGED_OUT
    }

    fn needs_network_probe(&self) -> bool {
        true
    }

    fn trust(&self, folder: &Path) -> Result<(), EnvError> {
        env::trust(folder)
    }

    fn command(&self, launch: &Launch) -> Vec<String> {
        launch.claude_command()
    }

    fn new_session_id(&self) -> Result<String, EnvError> {
        env::new_claude_id()
    }

    fn needs_session_folder(&self) -> bool {
        false
    }

    fn guard_reads_session_agents(&self) -> bool {
        false
    }

    fn refused_words(&self) -> &'static str {
        "A refused shell command is one command, not a shut shell. Try the `prw` word, or the Read and Glob tools, before you stop."
    }

    fn conversation_log(&self, folder: &Path, id: &str) -> Option<PathBuf> {
        Cli::Claude.conversation_log(folder, id)
    }

    fn skill_name(&self, skill: &str) -> String {
        if crate::paths::SESSION_ONLY.contains(&skill) {
            format!("prw:{skill}")
        } else {
            skill.to_string()
        }
    }

    fn has_skill_tool(&self) -> bool {
        true
    }

    fn claude_model_rules(&self) -> bool {
        true
    }

    fn models(&self, _state: &StateDir) -> Models {
        Models::claude()
    }

    fn default_model_label(&self) -> &'static str {
        "Default (Claude Code's)"
    }

    fn show_session(&self, state: &StateDir, session_id: &str) -> Result<Option<i32>, AttachError> {
        Attach::new(state).run(session_id)
    }

    fn has_local_usage_hold(&self) -> bool {
        true
    }
}
