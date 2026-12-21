use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::process::{self, Failed};
use crate::programs;
use crate::session::{env, EnvError};
use prw_types::computer::Computer;
use prw_types::conversationid::ConversationId;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;

use super::cliprovider::CliProvider;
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
use super::providererror::ProviderError;
use super::providerinfo::{
    ProviderInfo, FLAG_CLAUDE_MODEL_RULES, FLAG_GUARD_HELPER, FLAG_GUARD_MCP, FLAG_GUARD_OTHER,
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
const LIMIT: Duration = Duration::from_secs(30);
const MISSING: &str = "claude is not installed";
const LOGGED_OUT: &str = "claude is not logged in";
const ALLOWED: &str = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"lent by a handed change"}}"#;
const GUARD_ALLOWED: &str = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"passed PR Watch's guard"}}"#;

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
        | FLAG_GUARD_MCP
        | FLAG_GUARD_OTHER
        | FLAG_SKILL_TOOL
        | FLAG_CLAUDE_MODEL_RULES
        | FLAG_LOCAL_USAGE_HOLD,
    guard_denies: &[],
    guard_web_denies: &[],
    refused_words: "A refused shell command is one command, not a shut shell. Try the `{bin}` word, or the Read and Glob tools, before you stop.",
    session_skill_prefix: Some("prw:"),
    defaults: &DEFAULTS,
    fallback_default: ModelDefault {
        model: "sonnet",
        effort: "medium",
    },
    smallest: ModelDefault {
        model: "haiku",
        effort: "low",
    },
    log_source_suffix: "",
    attribution_prefixes: &["co-authored-by:", "claude-session:"],
    attribution_contains: &["generated with claude code", "generated with [claude code"],
    brain_rel: None,
    brain_log_rel: None,
    log_rel: None,
    settings_rel: Some(".claude/settings.json"),
    unset_env: &[],
    opening: None,
};

pub struct Claude;

impl Claude {
    pub fn dir() -> Option<PathBuf> {
        std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| Computer::user_dir().map(|home| home.join(".claude")))
    }

    pub fn slug(path: &Path) -> String {
        let canonical = HostPath::canonical_prefix(path);
        HostPath::strip_verbatim(&canonical.to_string_lossy())
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    }

    pub fn own_temp_root_for(
        system: System,
        uid: u32,
        temp_dir: &Path,
        claude_tmpdir: Option<&Path>,
    ) -> PathBuf {
        let leaf = match system {
            System::Windows => "claude".to_string(),
            System::Mac | System::Linux => format!("claude-{uid}"),
        };
        if let Some(base) = claude_tmpdir.filter(|dir| !dir.as_os_str().is_empty()) {
            return base.join(leaf);
        }
        match system {
            System::Mac => PathBuf::from(format!("/tmp/{leaf}")),
            System::Linux | System::Windows => temp_dir.join(leaf),
        }
    }

    pub fn own_temp_root() -> PathBuf {
        let claude_tmpdir = Self::claude_code_tmpdir();
        Self::own_temp_root_for(
            System::current(),
            Computer::user_id(),
            &std::env::temp_dir(),
            claude_tmpdir.as_deref(),
        )
    }

    fn claude_code_tmpdir() -> Option<PathBuf> {
        std::env::var_os("CLAUDE_CODE_TMPDIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
    }

    fn eq_part(system: System, a: &str, b: &str) -> bool {
        match system {
            System::Windows => a.eq_ignore_ascii_case(b),
            System::Mac | System::Linux => a == b,
        }
    }

    fn under_temp_root_in(system: System, resolved: &str, bases: &[String]) -> Option<Vec<String>> {
        bases.iter().find_map(|base| {
            let rest = HostPath::strip_prefix_text(system, resolved, base)?;
            let first = rest.first()?;
            let is_claude = match system {
                System::Windows => first.eq_ignore_ascii_case("claude"),
                System::Mac | System::Linux => first.starts_with("claude-"),
            };
            is_claude.then(|| rest[1..].to_vec())
        })
    }

    pub fn under_temp_root_for(
        system: System,
        resolved: &Path,
        temp_dir: &Path,
        claude_tmpdir: Option<&Path>,
    ) -> Option<Vec<String>> {
        let mut bases = Vec::new();
        if let Some(dir) = claude_tmpdir.filter(|dir| !dir.as_os_str().is_empty()) {
            bases.push(dir.to_string_lossy().into_owned());
        }
        match system {
            System::Mac => {
                bases.push("/tmp".into());
                bases.push("/private/tmp".into());
            }
            System::Linux => {
                bases.push("/tmp".into());
                bases.push(temp_dir.to_string_lossy().into_owned());
            }
            System::Windows => {
                bases.push(temp_dir.to_string_lossy().into_owned());
            }
        }
        Self::under_temp_root_in(system, &resolved.to_string_lossy(), &bases)
    }

    pub fn is_temp_root_for(
        system: System,
        resolved: &Path,
        temp_dir: &Path,
        claude_tmpdir: Option<&Path>,
    ) -> bool {
        Self::under_temp_root_for(system, resolved, temp_dir, claude_tmpdir).is_some()
    }

    pub fn in_claude_temp_for(
        system: System,
        resolved: &Path,
        temp_dir: &Path,
        claude_tmpdir: Option<&Path>,
        session: &ConversationId,
        folder: &str,
    ) -> bool {
        Self::under_temp_root_for(system, resolved, temp_dir, claude_tmpdir).is_some_and(|parts| {
            parts.len() > 3
                && Self::eq_part(system, &parts[1], session.as_str())
                && Self::eq_part(system, &parts[2], folder)
        })
    }

    fn temp_root(cwd: &Path, session: Option<&ConversationId>, sub: &str) -> Option<PathBuf> {
        let session = session?;
        let base = Self::own_temp_root();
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
        let system = System::current();
        Self::under_temp_root(resolved).is_some_and(|parts| {
            parts.len() > 3
                && Self::eq_part(system, &parts[1], session.as_str())
                && Self::eq_part(system, &parts[2], folder)
        })
    }

    pub fn is_temp_root(resolved: &Path) -> bool {
        Self::under_temp_root(resolved).is_some()
    }

    fn under_temp_root(resolved: &Path) -> Option<Vec<String>> {
        let system = System::current();
        let mut candidates = Vec::new();
        if let Some(dir) = Self::claude_code_tmpdir() {
            candidates.push(dir);
        }
        match system {
            System::Mac => candidates.push(PathBuf::from("/tmp")),
            System::Linux => {
                candidates.push(PathBuf::from("/tmp"));
                candidates.push(std::env::temp_dir());
            }
            System::Windows => candidates.push(std::env::temp_dir()),
        }
        let mut bases = Vec::new();
        for dir in candidates {
            let real = HostPath::canonical_prefix(&dir);
            bases.push(dir.to_string_lossy().into_owned());
            if real != dir {
                bases.push(real.to_string_lossy().into_owned());
            }
        }
        let resolved_real = HostPath::canonical_prefix(resolved);
        Self::under_temp_root_in(system, &resolved.to_string_lossy(), &bases).or_else(|| {
            (resolved_real != resolved)
                .then(|| Self::under_temp_root_in(system, &resolved_real.to_string_lossy(), &bases))
                .flatten()
        })
    }

    pub fn parse_account(raw: &str) -> Option<(String, Option<i64>)> {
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
        let label = match (email, plan) {
            (Some(email), Some(plan)) => format!("{email} · {plan}"),
            (Some(email), None) => email.to_string(),
            (None, Some(plan)) => plan,
            (None, None) => "Signed in".to_string(),
        };
        let expires_at = val["loginExpiresAt"]
            .as_str()
            .and_then(prw_types::clock::parse_rfc3339);
        Some((label, expires_at))
    }

    pub(crate) fn login_answer(out: &str) -> LoginStatus {
        let Ok(val) = serde_json::from_str::<Value>(out.trim()) else {
            return LoginStatus::NoAnswer("Claude Code gave no readable answer".into());
        };
        match val["loggedIn"].as_bool() {
            Some(true) => {
                let (label, expires_at) =
                    Self::parse_account(out).unwrap_or_else(|| ("Signed in".to_string(), None));
                LoginStatus::SignedIn(label, expires_at)
            }
            Some(false) => LoginStatus::SignedOut(LOGGED_OUT.into()),
            None => {
                LoginStatus::NoAnswer("Claude Code's answer did not say if it is signed in".into())
            }
        }
    }

    pub fn parse_account_label(raw: &str) -> Option<String> {
        Self::parse_account(raw).map(|(label, _)| label)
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

impl CliProvider for Claude {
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
        let Ok(claude) = self.program() else {
            return LoginStatus::SignedOut(MISSING.into());
        };
        let mut command = Command::new(claude);
        env::quiet(&mut command)
            .args(["auth", "status"])
            .current_dir(state);
        match process::run_raw(command, "claude", LIMIT) {
            Ok(raw) => Self::login_answer(&String::from_utf8_lossy(&raw.stdout)),
            Err(Failed::TimedOut) => LoginStatus::NoAnswer(format!(
                "Claude Code did not answer in {} s",
                LIMIT.as_secs()
            )),
            Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
                LoginStatus::NoAnswer(why.split_whitespace().collect::<Vec<_>>().join(" "))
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

    fn deliver_message(&self, _conversation_id: Option<ConversationId>, _text: &str) -> bool {
        false
    }

    fn read_hook(&self, payload: &Value) -> HookPayload {
        let detected = !super::agy::Agy.read_hook(payload).detected
            && (payload.get("tool_name").is_some()
                || payload.get("session_id").is_some()
                || payload.get("transcript_path").is_some()
                || payload.get("hook_event_name").is_some());
        let session_id = payload["session_id"]
            .as_str()
            .and_then(|id| id.parse().ok());
        HookPayload {
            detected,
            conversation_id: session_id.clone(),
            session_id,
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
            source: payload["source"].as_str().map(String::from),
            user_said: None,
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
            HookReply::Prompt { story, .. } => Some(story.to_string()),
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
            Ok(Ok(GuardVerdict::Plain)) => GuardReply {
                code: 0,
                stdout: None,
                stderr: None,
            },
            Ok(Ok(GuardVerdict::Allow | GuardVerdict::Heavy(_))) => GuardReply {
                code: 0,
                stdout: Some(GUARD_ALLOWED.into()),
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
        session: Option<ConversationId>,
    ) -> bool {
        let Some(ref session) = session else {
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
                    let system = System::current();
                    HostPath::strip_prefix(resolved, &projects).is_some_and(|rest| {
                        let parts: Vec<_> = rest.components().collect();
                        parts.len() > 3
                            && Self::eq_part(
                                system,
                                &parts[1].as_os_str().to_string_lossy(),
                                session.as_str(),
                            )
                            && Self::eq_part(
                                system,
                                &parts[2].as_os_str().to_string_lossy(),
                                "tool-results",
                            )
                    })
                });
                OwnPath::in_roots(resolved, &roots)
                    || in_saved
                    || Self::in_claude_temp(resolved, session, "tasks")
                    || Self::is_own_scratchpad(resolved, cwd, session)
            }
        }
    }

    fn scratchpad_folder(&self, cwd: &Path, session: Option<ConversationId>) -> Option<PathBuf> {
        Self::temp_root(cwd, session.as_ref(), "scratchpad")
    }

    fn conversation_log(&self, folder: &Path, id: &ConversationId) -> Option<PathBuf> {
        self.folder_log(folder, id)
            .or_else(|| SessionLog::claude_by_ids(&[id]).remove(id.as_str()))
    }

    fn folder_log(&self, folder: &Path, id: &ConversationId) -> Option<PathBuf> {
        let projects = Self::dir()?.join("projects");
        let log = projects
            .join(Self::slug(folder))
            .join(format!("{id}.jsonl"));
        log.is_file().then_some(log)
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

    fn usage_groups(&self, _state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        Ok(Vec::new())
    }

    fn usage_pool(&self, _model: &str) -> &'static str {
        "claude"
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
