use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::computer::Computer;
use crate::process::{self, Failed};
use crate::programs;
use crate::session::{attach::Attach, env, AttachError, EnvError};
use crate::statedir::StateDir;

use super::guardverdict::GuardVerdict;
use super::launch::Launch;
use super::models::Models;
use super::provider::Provider;
use super::tools::Tools;
use super::Cli;

const PLACES: [&str; 3] = [
    ".local/bin/claude",
    ".claude/local/claude",
    ".npm-global/bin/claude",
];
const LIMIT: Duration = Duration::from_secs(20);
const MISSING: &str = "claude is not installed";
const LOGGED_OUT: &str = "claude is not logged in";
const ALLOWED: &str = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"lent by a handed change"}}"#;

pub struct Claude;

impl Claude {
    pub fn dir() -> Option<PathBuf> {
        std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| Computer::user_dir().map(|home| home.join(".claude")))
    }

    fn slug(path: &Path) -> String {
        path.to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    }

    fn temp_root(cwd: &Path, session: Option<&str>, sub: &str) -> Option<PathBuf> {
        let session = session.filter(|id| !id.is_empty())?;
        let base = std::env::temp_dir().join("claude");
        Some(base.join(Self::slug(cwd)).join(session).join(sub))
    }

    fn saved_results_root(cwd: &Path, session: Option<&str>) -> Option<PathBuf> {
        let session = session.filter(|id| !id.is_empty())?;
        let projects = Self::dir()?.join("projects");
        Some(
            projects
                .join(Self::slug(cwd))
                .join(session)
                .join("tool-results"),
        )
    }

    fn in_claude_temp(resolved: &Path, session: &str, folder: &str) -> bool {
        let raw = PathBuf::from("/tmp");
        let real = std::fs::canonicalize(&raw).unwrap_or_else(|_| raw.clone());
        [raw, real].into_iter().any(|root| {
            resolved.strip_prefix(&root).is_ok_and(|rest| {
                let parts: Vec<_> = rest.components().collect();
                parts.len() > 4
                    && parts[0]
                        .as_os_str()
                        .to_string_lossy()
                        .starts_with("claude-")
                    && parts[2].as_os_str() == session
                    && parts[3].as_os_str() == folder
            })
        })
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

    fn guard_command(&self, prw: &Path, limits: &Value) -> String {
        let escaped = limits.to_string().replace('\'', "'\\''");
        format!("\"{}\" guard '{escaped}'", prw.display())
    }

    fn guard_session_id<'a>(&self, payload: &'a Value) -> Option<&'a str> {
        payload["session_id"].as_str()
    }

    fn guard_allows_helper(&self, _orchestrator: bool) -> bool {
        true
    }

    fn guard_allows_other(&self) -> bool {
        true
    }

    fn guard_denies(&self, _allow_web: bool) -> Vec<String> {
        Vec::new()
    }

    fn guard_reply(
        &self,
        outcome: Result<Result<GuardVerdict, String>, ()>,
    ) -> (u8, Option<String>, Option<String>) {
        match outcome {
            Ok(Ok(GuardVerdict::Heavy(_) | GuardVerdict::Plain)) => (0, None, None),
            Ok(Ok(GuardVerdict::Lent)) => (0, Some(ALLOWED.into()), None),
            Ok(Err(line)) => (2, None, Some(format!("PR Watch's guard: {line}."))),
            Err(()) => (2, None, Some("PR Watch's guard: internal failure.".into())),
        }
    }

    fn refused_words(&self) -> &'static str {
        "A refused shell command is one command, not a shut shell. Try the `prw` word, or the Read and Glob tools, before you stop."
    }

    fn parse_tool(&self, payload: &Value, cwd: PathBuf) -> Tools {
        Tools::parse_claude(payload, cwd)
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

    fn tool_output_roots(&self, cwd: &Path, session: Option<&str>) -> Vec<PathBuf> {
        [
            Self::saved_results_root(cwd, session),
            Self::temp_root(cwd, session, "tasks"),
            Self::temp_root(cwd, session, "scratchpad"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn scratchpad_roots(&self, cwd: &Path, session: Option<&str>) -> Vec<PathBuf> {
        Self::temp_root(cwd, session, "scratchpad")
            .into_iter()
            .collect()
    }

    fn is_own_tool_output(&self, resolved: &Path, session: Option<&str>) -> bool {
        let Some(session) = session.filter(|id| !id.is_empty()) else {
            return false;
        };
        let in_saved = Self::dir().is_some_and(|dir| {
            let projects = dir.join("projects");
            let real = std::fs::canonicalize(&projects).unwrap_or(projects.clone());
            [projects, real].into_iter().any(|root| {
                resolved.strip_prefix(&root).is_ok_and(|rest| {
                    let parts: Vec<_> = rest.components().collect();
                    parts.len() > 3
                        && parts[1].as_os_str() == session
                        && parts[2].as_os_str() == "tool-results"
                })
            })
        });
        in_saved
            || Self::in_claude_temp(resolved, session, "tasks")
            || self.is_own_scratchpad(resolved, Some(session))
    }

    fn is_own_scratchpad(&self, resolved: &Path, session: Option<&str>) -> bool {
        let Some(session) = session.filter(|id| !id.is_empty()) else {
            return false;
        };
        Self::in_claude_temp(resolved, session, "scratchpad")
    }

    fn memory_folder(&self, start: &Path) -> Option<PathBuf> {
        let name = Self::slug(start);
        let config = Self::dir()?;
        (name.len() <= 200).then(|| config.join("projects").join(name).join("memory"))
    }
}
