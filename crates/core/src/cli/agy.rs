use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use crate::process::{self, Failed};
use crate::programs;
use crate::reach;
use crate::session::env;
use crate::session::EnvError;
use prw_types::computer::Computer;
use prw_types::conversationid::ConversationId;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;

use super::agyworkspace::AgyWorkspace;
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
    ProviderInfo, FLAG_CONVERSATION_BINDS_FOLDER, FLAG_GUARD_READS_AGENTS, FLAG_SESSION_FOLDER,
};
use super::runcommand::RunCommand;
use super::stream::StreamEvent;
use super::tools::Tools;
use super::usagebucket::UsageBucket;
use super::usagegroup::UsageGroup;
use super::Cli;

const LIMIT: Duration = Duration::from_secs(20);
const USAGE_LIMIT: Duration = Duration::from_secs(90);
const MISSING: &str = "agy is not installed";
const LOGGED_OUT: &str = "agy is not logged in";

const DEFAULTS: [(&str, ModelDefault); 6] = [
    (
        "full",
        ModelDefault {
            model: "gemini-4-neon",
            effort: "high",
        },
    ),
    (
        "mine_first",
        ModelDefault {
            model: "gemini-4-neon",
            effort: "high",
        },
    ),
    (
        "planning",
        ModelDefault {
            model: "gemini-4-neon",
            effort: "high",
        },
    ),
    (
        "description",
        ModelDefault {
            model: "gemini-4-hydrogen",
            effort: "low",
        },
    ),
    (
        "watch",
        ModelDefault {
            model: "gemini-4-hydrogen",
            effort: "low",
        },
    ),
    (
        "building",
        ModelDefault {
            model: "gemini-pro-orchestrator-neon",
            effort: "high",
        },
    ),
];

const OPENING: &str = "Your task comes in the next message. Use no tool before it. If no message follows, answer \"ready\" and stop.";

const INFO: ProviderInfo = ProviderInfo {
    id: Cli::Agy,
    word: "agy",
    name: "Antigravity",
    install_url: "https://antigravity.google/docs/cli",
    sign_in_command: &["agy", "acp", "--login"],
    sign_in_on_terminal: true,
    logged_out_error: LOGGED_OUT,
    probe_url: None,
    probe_env: &[],
    login_probe_args: &["models"],
    flags: FLAG_SESSION_FOLDER | FLAG_GUARD_READS_AGENTS | FLAG_CONVERSATION_BINDS_FOLDER,
    guard_denies: &[
        "command(git merge *)",
        "command(git push --force *)",
        "command(git push -f *)",
        "schedule",
        "generate_image",
    ],
    guard_web_denies: &["search_web"],
    refused_words: "A refused shell command is one command, not a shut shell. Try the `{bin}` word, or the read_file tool, before you stop.",
    session_skill_prefix: None,
    defaults: &DEFAULTS,
    fallback_default: ModelDefault {
        model: "gemini-4-neon",
        effort: "medium",
    },
    smallest: ModelDefault {
        model: "gemini-4-hydrogen",
        effort: "low",
    },
    log_source_suffix: "-agy",
    attribution_prefixes: &["co-authored-by:"],
    attribution_contains: &["generated with antigravity"],
    brain_rel: Some(".gemini/antigravity-cli/brain"),
    brain_log_rel: Some(".system_generated/logs/transcript_full.jsonl"),
    log_rel: Some(".gemini/antigravity-cli/log"),
    settings_rel: Some(".gemini/antigravity-cli/settings.json"),
    unset_env: &["GEMINI_API_KEY"],
    opening: Some(OPENING),
};

pub struct Agy;

impl Agy {
    pub fn dir() -> Option<PathBuf> {
        Computer::user_dir().map(|home| home.join(".gemini").join("antigravity-cli"))
    }

    fn brain_root(session: Option<&ConversationId>) -> Option<PathBuf> {
        let session = session?;
        Some(Self::dir()?.join("brain").join(session.as_str()))
    }

    fn hook_text<'a>(payload: &'a Value, keys: &[&str]) -> Option<&'a str> {
        keys.iter()
            .find_map(|key| payload[*key].as_str().filter(|s| !s.is_empty()))
            .or_else(|| {
                payload.get("common").and_then(|common| {
                    keys.iter()
                        .find_map(|key| common[*key].as_str().filter(|s| !s.is_empty()))
                })
            })
    }

    fn brain_id_from_path(path: &str) -> Option<ConversationId> {
        let brain = Self::dir()?.join("brain");
        let expanded = Computer::expand_home(path);
        let rest = HostPath::strip_prefix(&expanded, &brain)?;
        let first = rest.components().next()?;
        match first {
            Component::Normal(name) => name.to_str()?.parse().ok(),
            _ => None,
        }
    }

    pub(crate) fn hook_conversation_id(payload: &Value) -> Option<ConversationId> {
        const ID_KEYS: [&str; 4] = [
            "conversationId",
            "conversation_id",
            "sessionId",
            "session_id",
        ];
        const PATH_KEYS: [&str; 4] = [
            "artifactDirectoryPath",
            "artifact_directory_path",
            "transcriptPath",
            "transcript_path",
        ];
        ID_KEYS
            .iter()
            .find_map(|key| payload[*key].as_str().and_then(|id| id.parse().ok()))
            .or_else(|| {
                payload.get("common").and_then(|common| {
                    ID_KEYS
                        .iter()
                        .find_map(|key| common[*key].as_str().and_then(|id| id.parse().ok()))
                })
            })
            .or_else(|| {
                PATH_KEYS.iter().find_map(|key| {
                    payload[*key]
                        .as_str()
                        .and_then(Self::brain_id_from_path)
                        .or_else(|| {
                            payload
                                .get("common")
                                .and_then(|common| common[*key].as_str())
                                .and_then(Self::brain_id_from_path)
                        })
                })
            })
    }

    pub(crate) fn login_error(why: &str) -> LoginStatus {
        let said = why
            .lines()
            .map(str::trim)
            .rev()
            .find(|line| !line.is_empty())
            .unwrap_or("agy failed")
            .to_string();
        if reach::reach(why).is_network() {
            return LoginStatus::NoAnswer(said);
        }
        let lower = why.to_lowercase().replace("authority", "");
        if ["auth", "login", "sign in", "unauthenticated", "credential"]
            .iter()
            .any(|word| lower.contains(word))
        {
            LoginStatus::SignedOut(LOGGED_OUT.into())
        } else {
            LoginStatus::NoAnswer(said)
        }
    }

    pub fn parse_usage_json(raw: &str) -> Result<Vec<UsageGroup>, ProviderError> {
        let parsed: Value = serde_json::from_str(raw)
            .map_err(|why| ProviderError::Failed(format!("bad agy usage json: {why}")))?;
        let groups = parsed["command"]["data"]["groups"]
            .as_array()
            .ok_or_else(|| ProviderError::Failed("agy usage json has no groups".to_string()))?;
        groups
            .iter()
            .map(|group| {
                Ok(UsageGroup {
                    name: group["name"].as_str().unwrap_or_default().to_string(),
                    description: group["description"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    buckets: group["buckets"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|bucket| {
                            let remaining_fraction =
                                bucket["remaining_fraction"].as_f64().ok_or_else(|| {
                                    ProviderError::Failed(
                                        "agy usage json has a bucket without remaining_fraction"
                                            .to_string(),
                                    )
                                })?;
                            Ok(UsageBucket {
                                id: bucket["id"].as_str().unwrap_or_default().to_string(),
                                name: bucket["name"].as_str().unwrap_or_default().to_string(),
                                window: bucket["window"].as_str().unwrap_or_default().to_string(),
                                remaining_fraction,
                                reset_time: bucket["reset_time"]
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_string(),
                            })
                        })
                        .collect::<Result<_, ProviderError>>()?,
                })
            })
            .collect()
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

    fn tokens(entry: &Value, step: u64, at_raw: &str) -> Option<LogTokens> {
        let has_usage = entry["input_tokens"].is_number()
            || entry["output_tokens"].is_number()
            || entry["cache_read_tokens"].is_number();
        has_usage.then(|| LogTokens {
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
        })
    }

    fn entry_time(entry: &Value) -> (Option<i64>, String) {
        let at_raw = entry["created_at"].as_str().unwrap_or_default().to_string();
        let at = SessionLog::parse_time(&at_raw);
        (at, at_raw)
    }

    fn entry_error(entry: &Value) -> (bool, String) {
        let status = entry["status"].as_str().unwrap_or_default();
        let error_code = entry["error"].as_str().unwrap_or_default().to_string();
        let is_error = status == "ERROR" || !error_code.is_empty();
        (is_error, error_code)
    }

    fn parse_user_entry(entry: &Value, opened: &mut bool) -> Option<LogEntry> {
        let raw_content = entry["content"].as_str().unwrap_or_default();
        let text = Self::strip_user_request(raw_content);
        *opened = text == OPENING;
        if *opened {
            return None;
        }
        let (at, at_raw) = Self::entry_time(entry);
        Some(LogEntry {
            who: LogWho::User,
            at,
            at_raw,
            text,
            thoughts: Vec::new(),
            calls: Vec::new(),
            results: Vec::new(),
            api_error: false,
            error_code: String::new(),
            meta: false,
            sidechain: false,
            tokens: None,
        })
    }

    fn parse_tool_calls(entry: &Value, step: u64, pending: &mut VecDeque<String>) -> Vec<LogCall> {
        entry["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(idx, call)| {
                let id = format!("step-{step}-{idx}");
                pending.push_back(id.clone());
                let args = call["args"].clone();
                let background = args["IsDaemon"] == true || args["run_in_background"] == true;
                LogCall {
                    id,
                    name: call["name"].as_str().unwrap_or_default().to_string(),
                    input: args,
                    background,
                }
            })
            .collect()
    }

    fn parse_planner_entry(
        entry: &Value,
        opened: bool,
        pending: &mut VecDeque<String>,
    ) -> LogEntry {
        let step = entry["step_index"].as_u64().unwrap_or(0);
        let (at, at_raw) = Self::entry_time(entry);
        let (is_error, error_code) = Self::entry_error(entry);
        let raw_content = entry["content"].as_str().unwrap_or_default();
        let calls = Self::parse_tool_calls(entry, step, pending);
        let unasked = opened && calls.is_empty() && !is_error;
        let tokens = Self::tokens(entry, step, &at_raw);
        let thoughts = entry["thinking"]
            .as_str()
            .filter(|s| !unasked && !s.trim().is_empty())
            .map(|s| vec![s.to_string()])
            .unwrap_or_default();
        LogEntry {
            who: LogWho::Model,
            at,
            at_raw,
            text: if unasked {
                String::new()
            } else {
                raw_content.trim().to_string()
            },
            thoughts,
            calls,
            results: Vec::new(),
            api_error: is_error,
            error_code,
            meta: false,
            sidechain: false,
            tokens,
        }
    }

    fn parse_generic_entry(entry: &Value, pending: &mut VecDeque<String>) -> LogEntry {
        let step = entry["step_index"].as_u64().unwrap_or(0);
        let (at, at_raw) = Self::entry_time(entry);
        let (is_error, error_code) = Self::entry_error(entry);
        let raw_content = entry["content"].as_str().unwrap_or_default();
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
        LogEntry {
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
        }
    }

    fn parse_other_entry(entry: &Value) -> LogEntry {
        let (at, at_raw) = Self::entry_time(entry);
        let (is_error, error_code) = Self::entry_error(entry);
        LogEntry {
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
        }
    }
    pub fn fallback_candidates(env: &programs::LookupEnv<'_>) -> Vec<PathBuf> {
        env.binary_candidates("agy", &[])
    }
}

impl CliProvider for Agy {
    fn info(&self) -> &'static ProviderInfo {
        &INFO
    }

    fn program(&self) -> Result<PathBuf, EnvError> {
        which::which("agy")
            .ok()
            .or_else(|| {
                if std::env::var_os("PRW_PLACES").is_some() {
                    return programs::find("agy");
                }
                programs::current_binary_candidates("agy", &[])
                    .into_iter()
                    .find(|place| place.is_file())
            })
            .ok_or(EnvError::NoAgy)
    }

    fn login_status(&self, state: &StateDir) -> LoginStatus {
        let Ok(agy) = self.program() else {
            return LoginStatus::SignedOut(MISSING.into());
        };
        let mut command = Command::new(agy);
        env::quiet(&mut command).args(["models"]).current_dir(state);
        match process::run_raw(command, "agy", LIMIT) {
            Ok(raw) if raw.code == 0 && !raw.stdout.trim_ascii().is_empty() => {
                LoginStatus::SignedIn("Signed in".to_string(), None)
            }
            Ok(raw) if raw.code == 0 => {
                LoginStatus::NoAnswer("Antigravity gave an empty list of models".into())
            }
            Ok(raw) => Self::login_error(&format!(
                "{} {}",
                String::from_utf8_lossy(&raw.stdout),
                String::from_utf8_lossy(&raw.stderr)
            )),
            Err(Failed::TimedOut) => LoginStatus::NoAnswer(format!(
                "Antigravity did not answer in {} s",
                LIMIT.as_secs()
            )),
            Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
                Self::login_error(&why)
            }
        }
    }

    fn models(&self, state: &StateDir) -> Models {
        Models::of(Cli::Agy, state)
    }

    fn trust(&self, _folder: &Path) -> Result<(), EnvError> {
        Ok(())
    }

    fn new_session_id(&self) -> Result<Option<ConversationId>, EnvError> {
        Ok(None)
    }

    fn command<'a>(&self, run: &'a RunCommand<'a>) -> Vec<String> {
        match run {
            RunCommand::Launch(launch) => launch.agy_command(),
            RunCommand::Headless(headless) => headless.agy_args(),
            RunCommand::Interactive(prompt) => {
                vec![INFO.word.to_string(), "-i".to_string(), prompt.to_string()]
            }
            RunCommand::Cloud { .. } => Vec::new(),
        }
    }

    fn read_hook(&self, payload: &Value) -> HookPayload {
        let detected = payload.get("toolCall").is_some()
            || payload.get("conversationId").is_some()
            || payload.get("conversation_id").is_some()
            || payload.get("transcriptPath").is_some()
            || payload.get("artifactDirectoryPath").is_some()
            || payload.get("artifact_directory_path").is_some()
            || payload.get("hookEventName").is_some();
        let call = payload.get("toolCall");
        let conversation_id = Self::hook_conversation_id(payload);
        HookPayload {
            detected,
            session_id: conversation_id.clone(),
            conversation_id,
            transcript_path: Self::hook_text(payload, &["transcriptPath", "transcript_path"])
                .map(String::from),
            tool_name: call
                .and_then(|c| c.get("name"))
                .and_then(Value::as_str)
                .map(String::from),
            tool_input: call.and_then(|c| c.get("args")).cloned(),
            tool_call_id: call
                .and_then(|c| c.get("id"))
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(String::from),
            last_assistant_message: payload["last_assistant_message"].as_str().map(String::from),
            stop_active: payload["stop_hook_active"] == true
                || payload["continuationActive"] == true,
            stop_incomplete: payload["fullyIdle"] == false,
            source: None,
            user_said: payload["lastUserInput"].as_str().map(String::from),
        }
    }

    fn hook_reply<'a>(&self, reply: &'a HookReply<'a>) -> Option<String> {
        match reply {
            HookReply::Ok { .. } | HookReply::Prompt { task: "", .. } => Some("{}\n".into()),
            HookReply::Prompt { task, .. } => Some(format!(
                "{}\n",
                json!({"injectSteps": [{"userMessage": task}]})
            )),
            HookReply::Ended { word, .. } => {
                if *word == "ask" {
                    Some("{\"decision\":\"allow\"}\n".into())
                } else {
                    Some("{}\n".into())
                }
            }
            HookReply::Start { story, .. } => {
                if story.trim().is_empty() {
                    Some("{}\n".into())
                } else {
                    Some(format!(
                        "{}\n",
                        json!({"injectSteps": [{"systemMessage": {"systemMessage": story}}]})
                    ))
                }
            }
            HookReply::Ask { .. } => Some("{\"decision\":\"allow\"}\n".into()),
            HookReply::StopOwed { reason } => Some(format!(
                "{}\n",
                json!({"decision": "continue", "reason": reason})
            )),
            HookReply::Context { text, .. } => Some(
                json!({ "injectSteps": [{ "systemMessage": { "systemMessage": text } }] })
                    .to_string(),
            ),
        }
    }

    fn hook_of_subagent(&self, own: &ConversationId, payload: &HookPayload) -> bool {
        payload
            .conversation_id
            .as_ref()
            .is_some_and(|conversation| conversation != own)
    }

    fn guard_command(&self, prw: &Path, limits: &Value) -> String {
        let escaped = limits.to_string().replace('\'', "'\\''");
        format!(
            "\"{}\" guard --cli {} '{escaped}'",
            prw.display(),
            INFO.word
        )
    }

    fn guard_hook_settings(&self, command: &str) -> String {
        Hooks::agy_guard_hooks(command)
    }

    fn guard_reply(&self, outcome: Result<Result<GuardVerdict, String>, ()>) -> GuardReply {
        let stdout = match outcome {
            Ok(Ok(
                GuardVerdict::Allow
                | GuardVerdict::Heavy(_)
                | GuardVerdict::Lent
                | GuardVerdict::Plain,
            )) => json!({"decision": "allow"}).to_string(),
            Ok(Ok(GuardVerdict::Deny(line))) => {
                json!({"decision": "deny", "reason": line}).to_string()
            }
            Ok(Err(line)) => {
                json!({"decision": "deny", "reason": format!("PR Watch's guard: {line}.")})
                    .to_string()
            }
            Err(()) => {
                json!({"decision": "deny", "reason": "PR Watch's guard failed inside."}).to_string()
            }
        };
        GuardReply {
            code: 0,
            stdout: Some(stdout),
            stderr: None,
        }
    }

    fn parse_tool(&self, payload: &Value, cwd: PathBuf) -> Tools {
        Tools::parse_agy(payload, cwd)
    }

    fn owns_path(
        &self,
        _kind: OwnPath,
        resolved: &Path,
        _cwd: &Path,
        session: Option<ConversationId>,
    ) -> bool {
        let Some(root) = Self::brain_root(session.as_ref()) else {
            return false;
        };
        OwnPath::in_roots(resolved, &[root])
    }

    fn scratchpad_folder(&self, _cwd: &Path, session: Option<ConversationId>) -> Option<PathBuf> {
        Self::brain_root(session.as_ref())
    }

    fn conversation_log(&self, _folder: &Path, id: &ConversationId) -> Option<PathBuf> {
        let log = Self::dir()?
            .join("brain")
            .join(id.as_str())
            .join(".system_generated")
            .join("logs")
            .join("transcript_full.jsonl");
        log.is_file().then_some(log)
    }

    fn folder_log(&self, folder: &Path, id: &ConversationId) -> Option<PathBuf> {
        if folder.as_os_str().is_empty() {
            return None;
        }
        let log = self.conversation_log(folder, id)?;
        AgyWorkspace::lookup(Self::dir(), id)
            .matches(folder)
            .then_some(log)
    }

    fn parse_log(&self, text: &str) -> Vec<LogEntry> {
        let mut out = Vec::new();
        let mut pending: VecDeque<String> = VecDeque::new();
        let mut opened = false;
        for entry in text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        {
            match entry["type"].as_str().unwrap_or_default() {
                "USER_INPUT" => {
                    if let Some(parsed) = Self::parse_user_entry(&entry, &mut opened) {
                        out.push(parsed);
                    }
                }
                "PLANNER_RESPONSE" => {
                    out.push(Self::parse_planner_entry(&entry, opened, &mut pending));
                }
                "GENERIC" => out.push(Self::parse_generic_entry(&entry, &mut pending)),
                _ => out.push(Self::parse_other_entry(&entry)),
            }
        }
        out
    }

    fn parse_stream_line(&self, line: &str, parent: &str) -> Option<StreamEvent> {
        StreamEvent::parse_agy(line, parent)
    }

    fn memory_folder(&self, _start: &Path) -> Option<PathBuf> {
        None
    }

    fn usage_groups(&self, state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        let agy = self.program().map_err(|_| ProviderError::NotInstalled)?;
        let mut command = Command::new(agy);
        env::quiet(&mut command)
            .args(["usage", "--json"])
            .current_dir(state);
        match process::run(command, "agy", USAGE_LIMIT) {
            Ok(reply) => Self::parse_usage_json(&reply.out),
            Err(Failed::TimedOut) => Err(ProviderError::TimedOut),
            Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
                Err(ProviderError::Failed(why))
            }
        }
    }

    fn usage_pool(&self, model: &str) -> &'static str {
        let low = model.to_ascii_lowercase();
        if low.contains("claude")
            || low.contains("gpt")
            || low.contains("opus")
            || low.contains("sonnet")
            || low.contains("haiku")
        {
            "agy-claude"
        } else {
            "agy-gemini"
        }
    }

    fn limit_hit<'a>(&self, source: &'a LimitSource<'a>) -> Option<LimitHit> {
        match source {
            LimitSource::Log(entries) => {
                for entry in entries.iter().rev() {
                    if entry.who == LogWho::Other && !entry.api_error {
                        continue;
                    }
                    let text = if entry.text.is_empty() {
                        entry.error_code.trim().to_string()
                    } else {
                        entry.text.trim().to_string()
                    };
                    let hit = entry.api_error
                        && (entry.error_code == "rate_limit"
                            || LimitHit::says(&text)
                            || Self::limit_text(&entry.text)
                            || Self::limit_text(&entry.error_code));
                    return hit.then_some(LimitHit { text, at: entry.at });
                }
                None
            }
            LimitSource::Screen(lines) => LimitHit::on_screen(lines)
                .or_else(|| {
                    LimitHit::screen_tail(lines)
                        .into_iter()
                        .find(|said| Self::limit_text(said))
                })
                .map(|text| LimitHit { text, at: None }),
        }
    }
}
