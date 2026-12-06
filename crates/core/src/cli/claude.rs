use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::computer::Computer;
use crate::process::{self, Failed};
use crate::programs;
use crate::session::{attach::Attach, env, AttachError, EnvError};
use crate::statedir::StateDir;
use crate::turn::{Turn, TOOLS};
use crate::TurnError;

use super::guardverdict::GuardVerdict;
use super::headless::Headless;
use super::hooks::Hooks;
use super::launch::Launch;
use super::log::SessionLog;
use super::logcall::LogCall;
use super::logentry::LogEntry;
use super::loginstatus::LoginStatus;
use super::logresult::LogResult;
use super::logtokens::LogTokens;
use super::logwho::LogWho;
use super::modeldefault::ModelDefault;
use super::models::Models;
use super::provider::Provider;
use super::providererror::ProviderError;
use super::stream::StreamEvent;
use super::tools::Tools;
use super::usagegroup::UsageGroup;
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
    pub fn parse_account_label(raw: &str) -> Option<String> {
        let val: Value = serde_json::from_str(raw).ok()?;
        if val["loggedIn"] == false {
            return None;
        }
        let email = val["email"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let plan = val["subscriptionType"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|raw| {
                let mut chars = raw.chars();
                let title = chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect()
                });
                if title.to_lowercase().ends_with("plan") {
                    title
                } else {
                    format!("{title} plan")
                }
            });
        match (email, plan) {
            (Some(email), Some(plan)) => Some(format!("{email} · {plan}")),
            (Some(email), None) => Some(email.to_string()),
            (None, Some(plan)) => Some(plan),
            (None, None) => Some("Signed in".to_string()),
        }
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

    fn sign_in_command(&self) -> &'static [&'static str] {
        &["claude", "auth", "login"]
    }

    fn login_status(&self, state: &StateDir) -> LoginStatus {
        let Some(claude) = programs::find("claude") else {
            return LoginStatus::SignedOut(MISSING.into());
        };
        let mut command = Command::new(claude);
        env::quiet(&mut command)
            .args(["auth", "status"])
            .current_dir(state);
        match process::run(command, "claude", LIMIT) {
            Ok(reply) if reply.out.replace(' ', "").contains("\"loggedIn\":false") => {
                LoginStatus::SignedOut(LOGGED_OUT.into())
            }
            Ok(reply) => LoginStatus::SignedIn(
                Self::parse_account_label(&reply.out).unwrap_or_else(|| "Signed in".to_string()),
            ),
            Err(Failed::TimedOut) => LoginStatus::SignedOut("claude did not answer in time".into()),
            Err(Failed::Said(why)) => {
                LoginStatus::SignedOut(why.split_whitespace().collect::<Vec<_>>().join(" "))
            }
        }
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
            Ok(Ok(GuardVerdict::Deny(line))) => (2, None, Some(line)),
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
        if id.is_empty() {
            return None;
        }
        let projects = Self::dir()?.join("projects");
        let real = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        [folder, real.as_path()]
            .iter()
            .map(|path| {
                let name: String = path
                    .to_string_lossy()
                    .chars()
                    .map(|sign| {
                        if sign.is_ascii_alphanumeric() {
                            sign
                        } else {
                            '-'
                        }
                    })
                    .collect();
                projects.join(name).join(format!("{id}.jsonl"))
            })
            .find(|log| log.is_file())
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

    fn default_for(&self, row: &str) -> ModelDefault {
        match row {
            "full" | "mine_first" | "planning" => ModelDefault {
                model: "opus",
                effort: "high",
            },
            "description" => ModelDefault {
                model: "haiku",
                effort: "low",
            },
            "checks" | "building" | "fix" => ModelDefault {
                model: "sonnet",
                effort: "high",
            },
            "watch" => ModelDefault {
                model: "sonnet",
                effort: "low",
            },
            _ => ModelDefault {
                model: "sonnet",
                effort: "medium",
            },
        }
    }

    fn show_session(&self, state: &StateDir, session_id: &str) -> Result<Option<i32>, AttachError> {
        Attach::new(state).run(session_id)
    }

    fn send_message(
        &self,
        _conversation_id: &str,
        text: &str,
        terminal_fallback: &dyn Fn(&str) -> Result<(), ProviderError>,
    ) -> Result<(), ProviderError> {
        terminal_fallback(text)
    }

    fn ask(&self, turn: &Turn) -> Result<String, TurnError> {
        let claude = programs::find("claude").ok_or(TurnError::NoClaudeCode)?;
        let tools = TOOLS.join(",");
        let mut command = Command::new(claude);
        env::quiet(&mut command)
            .args(["-p", turn.prompt, "--name", turn.name, "--tools", &tools])
            .arg("--allowedTools")
            .args(TOOLS)
            .args(["--permission-mode", "dontAsk", "--strict-mcp-config"]);
        for (flag, value) in [
            ("--model", turn.flags.model.as_str()),
            ("--effort", turn.flags.effort.as_str()),
        ] {
            if !value.is_empty() {
                command.args([flag, value]);
            }
        }
        command.current_dir(turn.folder);
        match process::run(command, "claude", turn.limit) {
            Ok(reply) => Ok(reply.out),
            Err(Failed::TimedOut) => Err(TurnError::TurnTimedOut(turn.name.to_string())),
            Err(Failed::Said(why)) => Err(TurnError::Said(why)),
        }
    }

    fn has_local_usage_hold(&self) -> bool {
        true
    }

    fn usage_groups(&self, _state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        Ok(Vec::new())
    }

    fn is_plan_limit_error(&self, entry: &LogEntry, says_limit: bool) -> bool {
        entry.api_error && (entry.error_code == "rate_limit" || says_limit)
    }

    fn is_limit_text(&self, _text: &str) -> bool {
        false
    }

    fn log_source(&self, base: &str) -> String {
        base.to_string()
    }

    fn log_includes_other_api_error(&self) -> bool {
        false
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

    fn headless_command(&self, headless: &Headless) -> Vec<String> {
        headless.claude_args()
    }

    fn guard_hook_settings(&self, command: &str) -> String {
        Hooks::claude_guard_settings(command)
    }

    fn parse_stream_line(&self, line: &str, parent: &str) -> Option<StreamEvent> {
        StreamEvent::parse_claude(line, parent)
    }

    fn detect_payload(&self, payload: &Value) -> bool {
        !super::agy::Agy.detect_payload(payload)
            && (payload.get("tool_name").is_some()
                || payload.get("session_id").is_some()
                || payload.get("transcript_path").is_some()
                || payload.get("hook_event_name").is_some())
    }

    fn hook_transcript_path<'a>(&self, payload: &'a Value) -> Option<&'a str> {
        payload["transcript_path"].as_str()
    }

    fn hook_context_output(&self, event: &str, text: &str) -> Value {
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": event,
                "additionalContext": text
            }
        })
    }

    fn hook_tool_and_input<'a>(&self, payload: &'a Value) -> Option<(&'a str, &'a Value)> {
        Some((
            payload.get("tool_name")?.as_str()?,
            payload.get("tool_input")?,
        ))
    }

    fn login_probe_args(&self) -> Vec<String> {
        [
            "-p", "Say ok", "--model", "haiku", "--effort", "low", "--tools", "",
        ]
        .into_iter()
        .map(String::from)
        .collect()
    }

    fn cloud_command(&self, program: &Path, task: &str) -> Option<Vec<String>> {
        Some(vec![
            program.display().to_string(),
            "--cloud".into(),
            task.into(),
        ])
    }

    fn interactive_command(&self, prompt: &str) -> Vec<String> {
        vec![self.word().to_string(), prompt.to_string()]
    }

    fn is_attribution_line(&self, line: &str) -> bool {
        let low = line.to_lowercase();
        low.starts_with("co-authored-by:")
            || low.starts_with("claude-session:")
            || low.contains("generated with claude code")
            || low.contains("generated with [claude code")
    }

    fn brain_log_in(&self, _brain: &Path, _id: &str) -> Option<PathBuf> {
        None
    }

    fn brain_dir_in(&self, _home: &Path) -> Option<PathBuf> {
        None
    }

    fn log_dir_in(&self, _home: &Path) -> Option<PathBuf> {
        None
    }

    fn settings_file_in(&self, home: &Path) -> Option<PathBuf> {
        Some(home.join(".claude/settings.json"))
    }

    fn unset_env(&self) -> &'static [&'static str] {
        &[]
    }

    fn parse_log(&self, text: &str) -> Vec<LogEntry> {
        text.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .map(|entry| {
                let at_raw = entry["timestamp"].as_str().unwrap_or_default().to_string();
                let at = SessionLog::parse_time(&at_raw);
                let kind = entry["type"].as_str().unwrap_or_default();
                let content = &entry["message"]["content"];
                let mut text_parts = Vec::new();
                let mut thoughts = Vec::new();
                let mut calls = Vec::new();
                let mut results = Vec::new();
                match content {
                    Value::String(s) => {
                        if !s.is_empty() {
                            text_parts.push(s.as_str());
                        }
                    }
                    Value::Array(blocks) => {
                        for block in blocks {
                            if block["type"] == "tool_use" {
                                calls.push(LogCall {
                                    id: block["id"].as_str().unwrap_or_default().to_string(),
                                    name: block["name"].as_str().unwrap_or_default().to_string(),
                                    background: block["input"]["run_in_background"] == true,
                                    input: block["input"].clone(),
                                });
                            } else if block["type"] == "tool_result" {
                                results.push(LogResult {
                                    call_id: block["tool_use_id"]
                                        .as_str()
                                        .unwrap_or_default()
                                        .to_string(),
                                    text: Self::content_text(&block["content"]),
                                    error: block["is_error"] == true,
                                });
                            } else if block["type"] == "thinking" {
                                if let Some(t) =
                                    block["thinking"].as_str().filter(|s| !s.trim().is_empty())
                                {
                                    thoughts.push(t.to_string());
                                }
                            } else if let Some(t) = block["text"].as_str() {
                                text_parts.push(t);
                            }
                        }
                    }
                    Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {}
                }
                let text = text_parts.join("\n");
                let who = match kind {
                    "user" if !results.is_empty() && text.is_empty() && calls.is_empty() => {
                        LogWho::Result
                    }
                    "user" => LogWho::User,
                    "assistant" => LogWho::Model,
                    _ => LogWho::Other,
                };
                let tokens = entry["message"]["usage"].is_object().then(|| {
                    let usage = &entry["message"]["usage"];
                    LogTokens {
                        model: entry["message"]["model"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string(),
                        input: usage["input_tokens"].as_f64().unwrap_or(0.0),
                        cache_read: usage["cache_read_input_tokens"].as_f64().unwrap_or(0.0),
                        cache_creation: usage["cache_creation_input_tokens"]
                            .as_f64()
                            .unwrap_or(0.0),
                        cache_creation_1h: usage["cache_creation"]["ephemeral_1h_input_tokens"]
                            .as_f64()
                            .unwrap_or(0.0),
                        output: usage["output_tokens"].as_f64().unwrap_or(0.0),
                        message_key: format!("{}:{}", entry["message"]["id"], entry["requestId"]),
                    }
                });
                LogEntry {
                    who,
                    at,
                    at_raw,
                    text,
                    thoughts,
                    calls,
                    results,
                    api_error: entry["isApiErrorMessage"] == true,
                    error_code: entry["error"].as_str().unwrap_or_default().to_string(),
                    meta: entry["isMeta"] == true,
                    sidechain: entry["isSidechain"] == true,
                    tokens,
                }
            })
            .collect()
    }
}

impl Claude {
    fn content_text(content: &Value) -> String {
        match content {
            Value::String(text) => text.clone(),
            Value::Array(parts) => parts
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => String::new(),
        }
    }
}
