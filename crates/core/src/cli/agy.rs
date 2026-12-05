use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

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

const LIMIT: Duration = Duration::from_secs(20);
const MISSING: &str = "agy is not installed";
const LOGGED_OUT: &str = "agy is not logged in";

pub struct Agy;

impl Agy {
    pub fn dir() -> Option<PathBuf> {
        Computer::user_dir().map(|home| home.join(".gemini").join("antigravity-cli"))
    }

    fn brain_root(session: Option<&str>) -> Option<PathBuf> {
        let session = session.filter(|id| !id.is_empty())?;
        Some(Self::dir()?.join("brain").join(session))
    }
}

impl Provider for Agy {
    fn id(&self) -> Cli {
        Cli::Agy
    }

    fn word(&self) -> &'static str {
        "agy"
    }

    fn name(&self) -> &'static str {
        "Antigravity"
    }

    fn sign_in_hint(&self) -> &'static str {
        "Run agy in a terminal and sign in."
    }

    fn program(&self) -> Result<PathBuf, EnvError> {
        which::which("agy")
            .ok()
            .or_else(|| {
                if std::env::var_os("PRW_PLACES").is_some() {
                    return programs::find("agy");
                }
                Computer::user_dir()
                    .map(|home| home.join(".local/bin/agy"))
                    .filter(|place| place.is_file())
            })
            .ok_or(EnvError::NoAgy)
    }

    fn signed_in(&self, state: &StateDir) -> Option<String> {
        let Some(agy) = programs::find("agy") else {
            return Some(MISSING.into());
        };
        let mut command = Command::new(agy);
        env::quiet(&mut command).args(["models"]).current_dir(state);
        match process::run(command, "agy", LIMIT) {
            Ok(reply) if !reply.out.trim().is_empty() => None,
            Ok(_) => Some(LOGGED_OUT.into()),
            Err(Failed::TimedOut) => Some("agy did not answer in time".into()),
            Err(Failed::Said(why)) => {
                let lower = why.to_lowercase();
                if ["auth", "login", "sign in", "unauthenticated", "credential"]
                    .iter()
                    .any(|word| lower.contains(word))
                {
                    Some(LOGGED_OUT.into())
                } else {
                    Some(why.split_whitespace().collect::<Vec<_>>().join(" "))
                }
            }
        }
    }

    fn is_logged_out_error(&self, why: &str) -> bool {
        why == LOGGED_OUT
    }

    fn needs_network_probe(&self) -> bool {
        false
    }

    fn trust(&self, _folder: &Path) -> Result<(), EnvError> {
        Ok(())
    }

    fn command(&self, launch: &Launch) -> Vec<String> {
        launch.agy_command()
    }

    fn new_session_id(&self) -> Result<String, EnvError> {
        Ok(String::new())
    }

    fn needs_session_folder(&self) -> bool {
        true
    }

    fn guard_reads_session_agents(&self) -> bool {
        true
    }

    fn guard_command(&self, prw: &Path, limits: &Value) -> String {
        let escaped = limits.to_string().replace('\'', "'\\''");
        format!(
            "\"{}\" guard --cli {} '{escaped}'",
            prw.display(),
            self.word()
        )
    }

    fn guard_session_id<'a>(&self, payload: &'a Value) -> Option<&'a str> {
        payload["conversationId"].as_str()
    }

    fn guard_allows_helper(&self, orchestrator: bool) -> bool {
        orchestrator
    }

    fn guard_allows_other(&self) -> bool {
        false
    }

    fn guard_denies(&self, allow_web: bool) -> Vec<String> {
        let mut rules = vec![
            "command(gh pr merge *)".into(),
            "command(git merge *)".into(),
            "command(git push --force *)".into(),
            "command(git push -f *)".into(),
            "schedule".into(),
            "generate_image".into(),
        ];
        if !allow_web {
            rules.push("search_web".into());
        }
        rules
    }

    fn guard_reply(
        &self,
        outcome: Result<Result<GuardVerdict, String>, ()>,
    ) -> (u8, Option<String>, Option<String>) {
        match outcome {
            Ok(Ok(GuardVerdict::Heavy(_) | GuardVerdict::Lent | GuardVerdict::Plain)) => {
                (0, Some(json!({"decision": "allow"}).to_string()), None)
            }
            Ok(Err(line)) => (
                0,
                Some(
                    json!({"decision": "deny", "reason": format!("PR Watch's guard: {line}.")})
                        .to_string(),
                ),
                None,
            ),
            Err(()) => (
                0,
                Some(
                    json!({"decision": "deny", "reason": "PR Watch's guard failed inside."})
                        .to_string(),
                ),
                None,
            ),
        }
    }

    fn refused_words(&self) -> &'static str {
        "A refused shell command is one command, not a shut shell. Try the `prw` word, or the read_file tool, before you stop."
    }

    fn parse_tool(&self, payload: &Value, cwd: PathBuf) -> Tools {
        Tools::parse_agy(payload, cwd)
    }

    fn conversation_log(&self, folder: &Path, id: &str) -> Option<PathBuf> {
        Cli::Agy.conversation_log(folder, id)
    }

    fn skill_name(&self, skill: &str) -> String {
        skill.to_string()
    }

    fn has_skill_tool(&self) -> bool {
        false
    }

    fn claude_model_rules(&self) -> bool {
        false
    }

    fn models(&self, state: &StateDir) -> Models {
        Models::of(Cli::Agy, state)
    }

    fn default_model_label(&self) -> &'static str {
        "Default (Antigravity's)"
    }

    fn show_session(&self, state: &StateDir, session_id: &str) -> Result<Option<i32>, AttachError> {
        Attach::new(state).run(session_id)
    }

    fn has_local_usage_hold(&self) -> bool {
        false
    }

    fn tool_output_roots(&self, _cwd: &Path, session: Option<&str>) -> Vec<PathBuf> {
        Self::brain_root(session).into_iter().collect()
    }

    fn scratchpad_roots(&self, _cwd: &Path, session: Option<&str>) -> Vec<PathBuf> {
        Self::brain_root(session).into_iter().collect()
    }

    fn is_own_tool_output(&self, resolved: &Path, session: Option<&str>) -> bool {
        self.is_own_scratchpad(resolved, session)
    }

    fn is_own_scratchpad(&self, resolved: &Path, session: Option<&str>) -> bool {
        let Some(root) = Self::brain_root(session) else {
            return false;
        };
        let real = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        resolved.starts_with(&root) || resolved.starts_with(&real)
    }

    fn memory_folder(&self, _start: &Path) -> Option<PathBuf> {
        None
    }
}
