use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::computer::Computer;
use crate::conversationid::ConversationId;
use crate::plan::{self, Plan};
use crate::process::{self, Failed};
use crate::programs;
use crate::session::{env, EnvError};
use crate::statedir::StateDir;
use crate::turn::{Turn, TOOLS};
use crate::{PlanError, TurnError};

use super::guardreply::GuardReply;
use super::guardverdict::GuardVerdict;
use super::hookpayload::HookPayload;
use super::hookreply::HookReply;
use super::hooks::Hooks;
use super::limithit::{LimitHit, LimitSource};
use super::log::SessionLog;
use super::logcall::LogCall;
use super::logentry::LogEntry;
use super::loginstatus::LoginStatus;
use super::logresult::LogResult;
use super::logtokens::LogTokens;
use super::logwho::LogWho;
use super::modeldefault::ModelDefault;
use super::models::Models;
use super::ownpath::OwnPath;
use super::provider::{Provider, MESSAGE_LIMIT};
use super::providererror::ProviderError;
use super::providerinfo::{
    ProviderInfo, FLAG_CLAUDE_MODEL_RULES, FLAG_GUARD_HELPER, FLAG_GUARD_OTHER,
    FLAG_LOCAL_USAGE_HOLD, FLAG_SKILL_TOOL,
};
use super::runcommand::RunCommand;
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
const MESSAGE_TOOLS: &str = "SendMessage,ToolSearch";

const DEFAULTS: [(&str, ModelDefault); 8] = [
    (
        "full",
        ModelDefault {
            model: "opus",
            effort: "high",
        },
    ),
    (
        "mine_first",
        ModelDefault {
            model: "opus",
            effort: "high",
        },
    ),
    (
        "planning",
        ModelDefault {
            model: "opus",
            effort: "high",
        },
    ),
    (
        "description",
        ModelDefault {
            model: "haiku",
            effort: "low",
        },
    ),
    (
        "checks",
        ModelDefault {
            model: "sonnet",
            effort: "high",
        },
    ),
    (
        "building",
        ModelDefault {
            model: "sonnet",
            effort: "high",
        },
    ),
    (
        "fix",
        ModelDefault {
            model: "sonnet",
            effort: "high",
        },
    ),
    (
        "watch",
        ModelDefault {
            model: "sonnet",
            effort: "low",
        },
    ),
];

const INFO: ProviderInfo = ProviderInfo {
    id: Cli::Claude,
    word: "claude",
    name: "Claude Code",
    sign_in_command: &["claude", "auth", "login"],
    logged_out_error: LOGGED_OUT,
    probe_url: Some("https://api.anthropic.com/"),
    probe_env: &["PRW_CLAUDE_URL", "ANTHROPIC_BASE_URL"],
    login_probe_args: &["-p", "Say ok", "--model", "haiku", "--effort", "low", "--tools", ""],
    flags: FLAG_GUARD_HELPER
        | FLAG_GUARD_OTHER
        | FLAG_SKILL_TOOL
        | FLAG_CLAUDE_MODEL_RULES
        | FLAG_LOCAL_USAGE_HOLD,
    guard_denies: &[],
    guard_web_denies: &[],
    refused_words: "A refused shell command is one command, not a shut shell. Try the `prw` word, or the Read and Glob tools, before you stop.",
    session_skill_prefix: Some("prw:"),
    defaults: &DEFAULTS,
    fallback_default: ModelDefault {
        model: "sonnet",
        effort: "medium",
    },
    log_source_suffix: "",
    attribution_prefixes: &["co-authored-by:", "claude-session:"],
    attribution_contains: &["generated with claude code", "generated with [claude code"],
    brain_rel: None,
    brain_log_rel: None,
    log_rel: None,
    settings_rel: Some(".claude/settings.json"),
    unset_env: &[],
};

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

    fn temp_root(cwd: &Path, session: Option<&ConversationId>, sub: &str) -> Option<PathBuf> {
        let session = session?;
        let base = std::env::temp_dir().join("claude");
        Some(base.join(Self::slug(cwd)).join(session.as_str()).join(sub))
    }

    fn saved_results_root(cwd: &Path, session: Option<&ConversationId>) -> Option<PathBuf> {
        let session = session?;
        let projects = Self::dir()?.join("projects");
        Some(
            projects
                .join(Self::slug(cwd))
                .join(session.as_str())
                .join("tool-results"),
        )
    }

    fn in_claude_temp(resolved: &Path, session: &ConversationId, folder: &str) -> bool {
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
                    && parts[2].as_os_str() == session.as_str()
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

    fn is_own_scratchpad(resolved: &Path, cwd: &Path, session: &ConversationId) -> bool {
        let roots: Vec<PathBuf> = Self::temp_root(cwd, Some(session), "scratchpad")
            .into_iter()
            .collect();
        OwnPath::in_roots(resolved, &roots) || Self::in_claude_temp(resolved, session, "scratchpad")
    }
}

impl Provider for Claude {
    fn info(&self) -> &'static ProviderInfo {
        &INFO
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

    fn models(&self, _state: &StateDir) -> Models {
        Models::claude()
    }

    fn trust(&self, folder: &Path) -> Result<(), EnvError> {
        env::trust(folder)
    }

    fn new_session_id(&self) -> Result<Option<ConversationId>, EnvError> {
        env::new_claude_id().map(Some)
    }

    fn command<'a>(&self, run: &'a RunCommand<'a>) -> Vec<String> {
        match run {
            RunCommand::Launch(launch) => launch.claude_command(),
            RunCommand::Headless(headless) => headless.claude_args(),
            RunCommand::Interactive(prompt) => vec![INFO.word.to_string(), prompt.to_string()],
            RunCommand::Cloud { program, task } => {
                vec![
                    program.display().to_string(),
                    "--cloud".into(),
                    (*task).into(),
                ]
            }
        }
    }

    fn deliver_message(&self, _conversation_id: Option<&ConversationId>, _text: &str) -> bool {
        false
    }

    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed> {
        let mut run = env::claude_command().map_err(|why| Failed::Said(why.to_string()))?;
        run.current_dir(dir)
            .args(["-p", prompt, "--name", name])
            .args([
                "--tools",
                MESSAGE_TOOLS,
                "--allowedTools",
                "SendMessage",
                "ToolSearch",
            ])
            .args([
                "--permission-mode",
                "dontAsk",
                "--strict-mcp-config",
                "--safe-mode",
            ]);
        process::run(run, "claude", Duration::from_secs(MESSAGE_LIMIT)).map(|reply| reply.out)
    }

    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError> {
        if turn.cli != INFO.id {
            return turn.cli.provider().turn(turn);
        }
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

    fn read_hook(&self, payload: &Value) -> HookPayload {
        let detected = !super::agy::Agy.read_hook(payload).detected
            && (payload.get("tool_name").is_some()
                || payload.get("session_id").is_some()
                || payload.get("transcript_path").is_some()
                || payload.get("hook_event_name").is_some());
        HookPayload {
            detected,
            session_id: payload["session_id"]
                .as_str()
                .and_then(|id| id.parse().ok()),
            conversation_id: None,
            transcript_path: payload["transcript_path"].as_str().map(String::from),
            tool_name: payload
                .get("tool_name")
                .and_then(Value::as_str)
                .map(String::from),
            tool_input: payload.get("tool_input").cloned(),
            tool_call_id: None,
            last_assistant_message: payload["last_assistant_message"].as_str().map(String::from),
            stop_active: payload["stop_hook_active"] == true
                || payload["continuationActive"] == true,
            stop_incomplete: false,
        }
    }

    fn hook_reply<'a>(&self, reply: &'a HookReply<'a>) -> Option<String> {
        match reply {
            HookReply::Ok { id, word } => Some(format!("{id}: {word}\n")),
            HookReply::Ended { id, word, story } => {
                if *word == "prompt" {
                    Some(story.to_string())
                } else {
                    Some(format!("{id} has ended\n"))
                }
            }
            HookReply::Start { id, .. } => Some(format!("{id}: start\n")),
            HookReply::Ask { id } => Some(format!("{id}: ask\n")),
            HookReply::Prompt { story } => Some(story.to_string()),
            HookReply::StopOwed { .. } => None,
            HookReply::Context { event, text } => Some(
                serde_json::json!({
                    "hookSpecificOutput": {
                        "hookEventName": event,
                        "additionalContext": text
                    }
                })
                .to_string(),
            ),
        }
    }

    fn guard_command(&self, prw: &Path, limits: &Value) -> String {
        let escaped = limits.to_string().replace('\'', "'\\''");
        format!("\"{}\" guard '{escaped}'", prw.display())
    }

    fn guard_hook_settings(&self, command: &str) -> String {
        Hooks::claude_guard_settings(command)
    }

    fn guard_reply(&self, outcome: Result<Result<GuardVerdict, String>, ()>) -> GuardReply {
        match outcome {
            Ok(Ok(GuardVerdict::Heavy(_) | GuardVerdict::Plain)) => GuardReply {
                code: 0,
                stdout: None,
                stderr: None,
            },
            Ok(Ok(GuardVerdict::Lent)) => GuardReply {
                code: 0,
                stdout: Some(ALLOWED.into()),
                stderr: None,
            },
            Ok(Ok(GuardVerdict::Deny(line))) => GuardReply {
                code: 2,
                stdout: None,
                stderr: Some(line),
            },
            Ok(Err(line)) => GuardReply {
                code: 2,
                stdout: None,
                stderr: Some(format!("PR Watch's guard: {line}.")),
            },
            Err(()) => GuardReply {
                code: 2,
                stdout: None,
                stderr: Some("PR Watch's guard: internal failure.".into()),
            },
        }
    }

    fn parse_tool(&self, payload: &Value, cwd: PathBuf) -> Tools {
        Tools::parse_claude(payload, cwd)
    }

    fn owns_path(
        &self,
        kind: OwnPath,
        resolved: &Path,
        cwd: &Path,
        session: Option<&ConversationId>,
    ) -> bool {
        let Some(session) = session else {
            return false;
        };
        match kind {
            OwnPath::Scratchpad => Self::is_own_scratchpad(resolved, cwd, session),
            OwnPath::ToolOutput => {
                let roots: Vec<PathBuf> = [
                    Self::saved_results_root(cwd, Some(session)),
                    Self::temp_root(cwd, Some(session), "tasks"),
                    Self::temp_root(cwd, Some(session), "scratchpad"),
                ]
                .into_iter()
                .flatten()
                .collect();
                let in_saved = Self::dir().is_some_and(|dir| {
                    let projects = dir.join("projects");
                    let real = std::fs::canonicalize(&projects).unwrap_or(projects.clone());
                    [projects, real].into_iter().any(|root| {
                        resolved.strip_prefix(&root).is_ok_and(|rest| {
                            let parts: Vec<_> = rest.components().collect();
                            parts.len() > 3
                                && parts[1].as_os_str() == session.as_str()
                                && parts[2].as_os_str() == "tool-results"
                        })
                    })
                });
                OwnPath::in_roots(resolved, &roots)
                    || in_saved
                    || Self::in_claude_temp(resolved, session, "tasks")
                    || Self::is_own_scratchpad(resolved, cwd, session)
            }
        }
    }

    fn scratchpad_folder(
        &self,
        cwd: &Path,
        session: Option<&ConversationId>,
    ) -> Option<PathBuf> {
        Self::temp_root(cwd, session, "scratchpad")
    }

    fn conversation_log(&self, folder: &Path, id: &ConversationId) -> Option<PathBuf> {
        let projects = Self::dir()?.join("projects");
        let real = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        [folder, real.as_path()]
            .iter()
            .map(|path| projects.join(Self::slug(path)).join(format!("{id}.jsonl")))
            .find(|log| log.is_file())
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

    fn parse_stream_line(&self, line: &str, parent: &str) -> Option<StreamEvent> {
        StreamEvent::parse_claude(line, parent)
    }

    fn memory_folder(&self, start: &Path) -> Option<PathBuf> {
        let name = Self::slug(start);
        let config = Self::dir()?;
        (name.len() <= 200).then(|| config.join("projects").join(name).join("memory"))
    }

    fn plan(&self) -> Result<Plan, PlanError> {
        plan::read()
    }

    fn usage_groups(&self, _state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        Ok(Vec::new())
    }

    fn limit_hit<'a>(&self, source: &'a LimitSource<'a>) -> Option<LimitHit> {
        match source {
            LimitSource::Log(entries) => {
                for entry in entries.iter().rev() {
                    if entry.who == LogWho::Other {
                        continue;
                    }
                    let text = if entry.text.is_empty() {
                        entry.error_code.trim().to_string()
                    } else {
                        entry.text.trim().to_string()
                    };
                    let hit = entry.api_error
                        && (entry.error_code == "rate_limit" || LimitHit::says(&text));
                    return hit.then_some(LimitHit { text, at: entry.at });
                }
                None
            }
            LimitSource::Screen(lines) => {
                LimitHit::on_screen(lines).map(|text| LimitHit { text, at: None })
            }
        }
    }
}
