use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use crate::computer::Computer;
use crate::process::{self, Failed};
use crate::programs;
use crate::session::{attach::Attach, env, AttachError, EnvError};
use crate::statedir::StateDir;
use crate::turn::{agy_args, agy_response, Turn};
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
use super::usagebucket::UsageBucket;
use super::usagegroup::UsageGroup;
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

    fn sign_in_command(&self) -> &'static [&'static str] {
        &["agy", "acp", "--login"]
    }

    fn login_status(&self, state: &StateDir) -> LoginStatus {
        let Some(agy) = programs::find("agy") else {
            return LoginStatus::SignedOut(MISSING.into());
        };
        let mut command = Command::new(agy);
        env::quiet(&mut command).args(["models"]).current_dir(state);
        match process::run(command, "agy", LIMIT) {
            Ok(reply) if !reply.out.trim().is_empty() => {
                LoginStatus::SignedIn("Signed in".to_string())
            }
            Ok(_) => LoginStatus::SignedOut(LOGGED_OUT.into()),
            Err(Failed::TimedOut) => LoginStatus::SignedOut("agy did not answer in time".into()),
            Err(Failed::Said(why)) => {
                let lower = why.to_lowercase();
                if ["auth", "login", "sign in", "unauthenticated", "credential"]
                    .iter()
                    .any(|word| lower.contains(word))
                {
                    LoginStatus::SignedOut(LOGGED_OUT.into())
                } else {
                    LoginStatus::SignedOut(why.split_whitespace().collect::<Vec<_>>().join(" "))
                }
            }
        }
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
            Ok(Ok(GuardVerdict::Deny(line))) => (
                0,
                Some(json!({"decision": "deny", "reason": line}).to_string()),
                None,
            ),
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

    fn conversation_log(&self, _folder: &Path, id: &str) -> Option<PathBuf> {
        if id.is_empty() {
            return None;
        }
        let log = Self::dir()?
            .join("brain")
            .join(id)
            .join(".system_generated")
            .join("logs")
            .join("transcript_full.jsonl");
        log.is_file().then_some(log)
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

    fn default_for(&self, row: &str) -> ModelDefault {
        match row {
            "full" | "mine_first" | "planning" => ModelDefault {
                model: "gemini-4-neon",
                effort: "high",
            },
            "description" | "watch" => ModelDefault {
                model: "gemini-4-hydrogen",
                effort: "low",
            },
            "checks" | "fix" => ModelDefault {
                model: "gemini-4-carbon",
                effort: "high",
            },
            "building" => ModelDefault {
                model: "gemini-pro-orchestrator-neon",
                effort: "high",
            },
            _ => ModelDefault {
                model: "gemini-4-carbon",
                effort: "medium",
            },
        }
    }

    fn show_session(&self, state: &StateDir, session_id: &str) -> Result<Option<i32>, AttachError> {
        Attach::new(state).run(session_id)
    }

    fn send_message(
        &self,
        conversation_id: &str,
        text: &str,
        terminal_fallback: &dyn Fn(&str) -> Result<(), ProviderError>,
    ) -> Result<(), ProviderError> {
        let has_ls = std::env::var_os("ANTIGRAVITY_LS_ADDRESS").is_some_and(|val| !val.is_empty());
        if has_ls && !conversation_id.is_empty() {
            if let Some(bin) = programs::find("agentapi") {
                let mut command = Command::new(bin);
                command.args(["send-message", conversation_id, text]);
                if process::run(command, "agentapi", LIMIT).is_ok() {
                    return Ok(());
                }
            }
        }
        terminal_fallback(text)
    }

    fn ask(&self, turn: &Turn) -> Result<String, TurnError> {
        let agy = programs::find("agy").ok_or(TurnError::NoAgy)?;
        let mut command = Command::new(agy);
        env::quiet(&mut command)
            .args(agy_args(turn))
            .current_dir(turn.folder);
        match process::run(command, "agy", turn.limit) {
            Ok(reply) => Ok(agy_response(&reply.out)),
            Err(Failed::TimedOut) => Err(TurnError::TurnTimedOut(turn.name.to_string())),
            Err(Failed::Said(why)) => Err(TurnError::Said(why)),
        }
    }

    fn has_local_usage_hold(&self) -> bool {
        false
    }

    fn usage_groups(&self, state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        let agy = programs::find("agy").ok_or(ProviderError::NotInstalled)?;
        let mut command = Command::new(agy);
        env::quiet(&mut command)
            .args(["usage", "--json"])
            .current_dir(state);
        match process::run(command, "agy", LIMIT) {
            Ok(reply) => Self::parse_usage_json(&reply.out),
            Err(Failed::TimedOut) => Err(ProviderError::TimedOut),
            Err(Failed::Said(why)) => Err(ProviderError::Failed(why)),
        }
    }

    fn is_plan_limit_error(&self, entry: &LogEntry, says_limit: bool) -> bool {
        entry.api_error
            && (entry.error_code == "rate_limit"
                || says_limit
                || self.is_limit_text(&entry.text)
                || self.is_limit_text(&entry.error_code))
    }

    fn is_limit_text(&self, text: &str) -> bool {
        Self::limit_text(text)
    }

    fn log_source(&self, base: &str) -> String {
        format!("{base}-agy")
    }

    fn log_includes_other_api_error(&self) -> bool {
        true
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

    fn headless_command(&self, headless: &Headless) -> Vec<String> {
        headless.agy_args()
    }

    fn guard_hook_settings(&self, command: &str) -> String {
        Hooks::agy_guard_hooks(command)
    }

    fn parse_stream_line(&self, line: &str, parent: &str) -> Option<StreamEvent> {
        StreamEvent::parse_agy(line, parent)
    }

    fn detect_payload(&self, payload: &Value) -> bool {
        payload.get("toolCall").is_some()
            || payload.get("conversationId").is_some()
            || payload.get("transcriptPath").is_some()
            || payload.get("hookEventName").is_some()
    }

    fn hook_transcript_path<'a>(&self, payload: &'a Value) -> Option<&'a str> {
        payload["transcriptPath"].as_str()
    }

    fn hook_context_output(&self, _event: &str, text: &str) -> Value {
        json!({ "injectSteps": [{ "systemMessage": { "systemMessage": text } }] })
    }

    fn hook_tool_and_input<'a>(&self, payload: &'a Value) -> Option<(&'a str, &'a Value)> {
        let call = payload.get("toolCall")?;
        Some((call.get("name")?.as_str()?, call.get("args")?))
    }

    fn login_probe_args(&self) -> Vec<String> {
        vec!["models".into()]
    }

    fn cloud_command(&self, _program: &Path, _task: &str) -> Option<Vec<String>> {
        None
    }

    fn interactive_command(&self, prompt: &str) -> Vec<String> {
        vec![
            self.word().to_string(),
            "-i".to_string(),
            prompt.to_string(),
        ]
    }

    fn is_attribution_line(&self, line: &str) -> bool {
        let low = line.to_lowercase();
        low.starts_with("co-authored-by:") || low.contains("generated with antigravity")
    }

    fn brain_log_in(&self, brain: &Path, id: &str) -> Option<PathBuf> {
        if id.is_empty() {
            return None;
        }
        let log = brain
            .join(id)
            .join(".system_generated/logs/transcript_full.jsonl");
        log.is_file().then_some(log)
    }

    fn brain_dir_in(&self, home: &Path) -> Option<PathBuf> {
        Some(home.join(".gemini/antigravity-cli/brain"))
    }

    fn log_dir_in(&self, home: &Path) -> Option<PathBuf> {
        Some(home.join(".gemini/antigravity-cli/log"))
    }

    fn settings_file_in(&self, home: &Path) -> Option<PathBuf> {
        Some(home.join(".gemini/antigravity-cli/settings.json"))
    }

    fn unset_env(&self) -> &'static [&'static str] {
        &["GEMINI_API_KEY"]
    }

    fn parse_log(&self, text: &str) -> Vec<LogEntry> {
        let mut out = Vec::new();
        let mut pending: VecDeque<String> = VecDeque::new();
        for entry in text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        {
            let step = entry["step_index"].as_u64().unwrap_or(0);
            let at_raw = entry["created_at"].as_str().unwrap_or_default().to_string();
            let at = SessionLog::parse_time(&at_raw);
            let kind = entry["type"].as_str().unwrap_or_default();
            let status = entry["status"].as_str().unwrap_or_default();
            let error_code = entry["error"].as_str().unwrap_or_default().to_string();
            let is_error = status == "ERROR" || !error_code.is_empty();
            let raw_content = entry["content"].as_str().unwrap_or_default();
            match kind {
                "USER_INPUT" => out.push(LogEntry {
                    who: LogWho::User,
                    at,
                    at_raw,
                    text: Self::strip_user_request(raw_content),
                    thoughts: Vec::new(),
                    calls: Vec::new(),
                    results: Vec::new(),
                    api_error: false,
                    error_code: String::new(),
                    meta: false,
                    sidechain: false,
                    tokens: None,
                }),
                "PLANNER_RESPONSE" => {
                    let mut calls = Vec::new();
                    for (idx, call) in entry["tool_calls"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let id = format!("step-{step}-{idx}");
                        pending.push_back(id.clone());
                        let args = call["args"].clone();
                        let background =
                            args["IsDaemon"] == true || args["run_in_background"] == true;
                        calls.push(LogCall {
                            id,
                            name: call["name"].as_str().unwrap_or_default().to_string(),
                            input: args,
                            background,
                        });
                    }
                    let has_usage = entry["input_tokens"].is_number()
                        || entry["output_tokens"].is_number()
                        || entry["cache_read_tokens"].is_number();
                    let tokens = has_usage.then(|| LogTokens {
                        model: entry["model"].as_str().unwrap_or_default().to_string(),
                        input: entry["input_tokens"].as_f64().unwrap_or(0.0),
                        cache_read: entry["cache_read_tokens"].as_f64().unwrap_or(0.0),
                        cache_creation: 0.0,
                        cache_creation_1h: 0.0,
                        output: entry["output_tokens"].as_f64().unwrap_or(0.0),
                        message_key: if entry["step_index"].is_null() {
                            String::new()
                        } else {
                            format!("{step}:{at_raw}")
                        },
                    });
                    let thoughts = entry["thinking"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| vec![s.to_string()])
                        .unwrap_or_default();
                    out.push(LogEntry {
                        who: LogWho::Model,
                        at,
                        at_raw,
                        text: raw_content.trim().to_string(),
                        thoughts,
                        calls,
                        results: Vec::new(),
                        api_error: is_error,
                        error_code,
                        meta: false,
                        sidechain: false,
                        tokens,
                    });
                }
                "GENERIC" => {
                    let call_id = pending
                        .pop_front()
                        .unwrap_or_else(|| format!("step-{step}"));
                    let result_text = if raw_content.is_empty() {
                        error_code.clone()
                    } else if !error_code.is_empty() && !raw_content.contains(&error_code) {
                        format!("{raw_content}\n{error_code}")
                    } else {
                        raw_content.to_string()
                    };
                    out.push(LogEntry {
                        who: LogWho::Result,
                        at,
                        at_raw,
                        text: String::new(),
                        thoughts: Vec::new(),
                        calls: Vec::new(),
                        results: vec![LogResult {
                            call_id,
                            text: result_text,
                            error: is_error,
                        }],
                        api_error: false,
                        error_code,
                        meta: false,
                        sidechain: false,
                        tokens: None,
                    });
                }
                _ => out.push(LogEntry {
                    who: LogWho::Other,
                    at,
                    at_raw,
                    text: String::new(),
                    thoughts: Vec::new(),
                    calls: Vec::new(),
                    results: Vec::new(),
                    api_error: is_error,
                    error_code,
                    meta: true,
                    sidechain: false,
                    tokens: None,
                }),
            }
        }
        out
    }
}

impl Agy {
    pub fn parse_usage_json(raw: &str) -> Result<Vec<UsageGroup>, ProviderError> {
        let parsed: Value = serde_json::from_str(raw)
            .map_err(|why| ProviderError::Failed(format!("bad agy usage json: {why}")))?;
        let groups = parsed["command"]["data"]["groups"]
            .as_array()
            .ok_or_else(|| ProviderError::Failed("agy usage json has no groups".to_string()))?;
        Ok(groups
            .iter()
            .map(|group| UsageGroup {
                name: group["name"].as_str().unwrap_or_default().to_string(),
                description: group["description"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                buckets: group["buckets"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|bucket| UsageBucket {
                        id: bucket["id"].as_str().unwrap_or_default().to_string(),
                        name: bucket["name"].as_str().unwrap_or_default().to_string(),
                        window: bucket["window"].as_str().unwrap_or_default().to_string(),
                        remaining_fraction: bucket["remaining_fraction"].as_f64().unwrap_or(1.0),
                        reset_time: bucket["reset_time"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string(),
                    })
                    .collect(),
            })
            .collect())
    }

    pub fn limit_text(text: &str) -> bool {
        let lower = text.to_lowercase();
        lower.contains("quota")
            || lower.contains("rate limit")
            || lower.contains("rate_limit")
            || lower.contains("resource_exhausted")
            || lower.contains("too many requests")
            || lower.contains("429")
    }

    fn strip_user_request(raw: &str) -> String {
        if let Some((_, after)) = raw.split_once("<USER_REQUEST>") {
            if let Some((inside, _)) = after.split_once("</USER_REQUEST>") {
                return inside.trim().to_string();
            }
        }
        raw.trim().to_string()
    }
}
