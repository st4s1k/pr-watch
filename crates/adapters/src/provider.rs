use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use serde_json::{json, Map, Value};

use crate::agyguard::AgyGuardDir;
use crate::httpbody::{self, BodyError, HttpBody};
use crate::testenv::TestEnv;
use prw_core::cli::hooks::Hooks;
use prw_core::cli::provider::{Provider, MESSAGE_LIMIT};
use prw_core::cli::Cli;
use prw_core::plan::{parse, Plan, LONGEST_WAIT, SHORTEST_WAIT};
use prw_core::process::{self, Failed};
use prw_core::session::{env, start, Tool};
use prw_core::turn::Turn;
use prw_core::{PlanError, TurnError};
use prw_types::clock;

const MESSAGE_TOOLS: &str = "SendMessage,ToolSearch";
const TOOLS: &str = "Read,Glob,Grep,Skill";
const SKILLS: [&str; 2] = ["ticket-workflow", "prw-ticket-workflow"];
const CLAUDE_TOKENS_DENY: [&str; 24] = [
    "Read(**/tokens)",
    "Read(**/tokens*)",
    "Read(**/tokens/**)",
    "Read(//**/tokens)",
    "Read(//**/tokens*)",
    "Read(//**/tokens/**)",
    "Grep(**/tokens)",
    "Grep(**/tokens*)",
    "Grep(**/tokens/**)",
    "Grep(//**/tokens)",
    "Grep(//**/tokens*)",
    "Grep(//**/tokens/**)",
    "Glob(**/tokens)",
    "Glob(**/tokens*)",
    "Glob(**/tokens/**)",
    "Glob(//**/tokens)",
    "Glob(//**/tokens*)",
    "Glob(//**/tokens/**)",
    "LS(**/tokens)",
    "LS(**/tokens*)",
    "LS(**/tokens/**)",
    "LS(//**/tokens)",
    "LS(//**/tokens*)",
    "LS(//**/tokens/**)",
];
const AGY_READ_ONLY_DENY: [&str; 28] = [
    "command(*)",
    "write_file",
    "edit_file",
    "delete_file",
    "search_web",
    "web_fetch",
    "fetch_url",
    "read_url_content",
    "mcp_*",
    "call_mcp_tool",
    "invoke_subagent",
    "define_subagent",
    "manage_subagents",
    "run_workflow",
    "swarm",
    "schedule",
    "generate_image",
    "read_file(**/tokens)",
    "read_file(**/tokens*)",
    "read_file(**/tokens/**)",
    "view_file(**/tokens*)",
    "view_file(**/tokens/**)",
    "grep_search(**/tokens*)",
    "grep_search(**/tokens/**)",
    "find_by_name(**/tokens*)",
    "find_by_name(**/tokens/**)",
    "list_dir(**/tokens*)",
    "list_dir(**/tokens/**)",
];
const ENTRY: &str = "Claude Code-credentials";
const ADDRESS: &str = "https://api.anthropic.com/api/oauth/usage";
const USER_AGENT: &str = "claude-code/2.1.0";
const LIMIT: Duration = Duration::from_secs(10);
const LIMIT_STAND_IN: &str = "PRW_PLAN_LIMIT_MS";
const TYPE_STAND_IN: &str = "PRW_PLAN_TYPE";

pub struct HostProvider;

impl Provider for HostProvider {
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
                "--settings",
            ])
            .arg(json!({"permissions": {"blockReadsOutsideWorkingDirectories": true}}).to_string());
        process::run(run, "claude", Duration::from_secs(MESSAGE_LIMIT)).map(|reply| reply.out)
    }

    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError> {
        match turn.cli {
            Cli::Claude => Self::claude_turn(turn),
            Cli::Agy => Self::agy_turn(turn),
        }
    }

    fn plan(&self) -> Result<Plan, PlanError> {
        read()
    }
}

impl HostProvider {
    fn claude_scope(turn: &Turn) -> (&'static str, Vec<PathBuf>, Vec<String>) {
        if turn.no_tools {
            return ("", Vec::new(), Vec::new());
        }
        let folders = Self::folders(turn);
        let allow: Vec<String> = std::iter::once("Skill".to_string())
            .chain(folders.iter().map(|dir| read_rule(dir)))
            .collect();
        (TOOLS, folders, allow)
    }

    pub(crate) fn read_only_guard_command(
        cli: Cli,
        readable: &[PathBuf],
    ) -> Result<String, TurnError> {
        let prw = start::tool(Tool::PrWatch)
            .or_else(|_| start::program())
            .map_err(|why| TurnError::Said(why.to_string()))?;
        let read: Vec<String> = readable
            .iter()
            .map(|dir| dir.display().to_string())
            .collect();
        let limits = json!({
            "kind": "plan",
            "read_only": true,
            "folders": [],
            "read": read,
        });
        Ok(cli.provider().guard_command(&prw, &limits))
    }

    fn claude_turn(turn: &Turn) -> Result<String, TurnError> {
        let claude = Cli::Claude.program().map_err(|_| TurnError::NoClaudeCode)?;
        let (tools, folders, allow) = Self::claude_scope(turn);
        let mut settings = json!({
            "permissions": {
                "blockReadsOutsideWorkingDirectories": true,
                "allow": allow,
                "deny": CLAUDE_TOKENS_DENY,
            }
        });
        if !turn.no_tools {
            settings["disableAllHooks"] = json!(false);
            let command = Self::read_only_guard_command(Cli::Claude, &folders)?;
            let guard_settings: Value =
                serde_json::from_str(&Hooks::claude_guard_settings(&command))
                    .map_err(|why| TurnError::Said(why.to_string()))?;
            if let Some(hooks) = guard_settings.get("hooks").cloned() {
                settings["hooks"] = hooks;
            }
        }
        let mut command = Command::new(claude);
        env::quiet(&mut command)
            .args(["-p", turn.prompt, "--name", turn.name, "--tools", tools])
            .args(["--permission-mode", "dontAsk", "--strict-mcp-config"])
            .args(["--settings", &settings.to_string()]);
        for dir in &folders {
            command.arg("--add-dir").arg(dir);
        }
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
            Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
                Err(TurnError::Said(why))
            }
        }
    }

    fn folders(turn: &Turn) -> Vec<PathBuf> {
        let skills = prw_core::claude::skills_folder();
        std::iter::once(turn.folder.to_path_buf())
            .chain(turn.reads.iter().cloned())
            .chain(
                skills
                    .into_iter()
                    .flat_map(|root| SKILLS.map(move |name| root.join(name))),
            )
            .collect()
    }

    fn agy_turn(turn: &Turn) -> Result<String, TurnError> {
        let agy = Cli::Agy.program().map_err(|_| TurnError::NoAgy)?;
        let guard_dir = (!turn.no_tools)
            .then(|| AgyGuardDir::create(&Self::folders(turn)))
            .transpose()?;
        let args = agy_args(turn, guard_dir.as_ref().map(AgyGuardDir::path))?;
        let mut command = Command::new(agy);
        env::quiet(&mut command).args(args).current_dir(turn.folder);
        match process::run(command, "agy", turn.limit) {
            Ok(reply) => Ok(agy_response(&reply.out)),
            Err(Failed::TimedOut) => Err(TurnError::TurnTimedOut(turn.name.to_string())),
            Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
                Err(TurnError::Said(why))
            }
        }
    }
}

fn read_rule(dir: &Path) -> String {
    let normalized = dir.to_string_lossy().replace('\\', "/");
    let cleaned = normalized
        .strip_prefix("//?/")
        .unwrap_or(&normalized)
        .trim_end_matches('/');
    if cleaned.is_empty() {
        "Read(/**)".to_string()
    } else {
        format!("Read({cleaned}/**)")
    }
}

fn agy_response(raw: &str) -> String {
    serde_json::from_str::<Value>(raw)
        .ok()
        .and_then(|parsed| parsed["response"].as_str().map(str::to_string))
        .unwrap_or_else(|| raw.to_string())
}

fn agy_args(turn: &Turn, guard_dir: Option<&Path>) -> Result<Vec<String>, TurnError> {
    let timeout = format!("{}s", turn.limit.as_secs().max(1));
    let mut settings = Map::new();
    let mut add_dirs = Vec::new();
    if turn.no_tools {
        settings.insert("permissions".into(), json!({"deny": ["*"]}));
    } else {
        let mut trusted = Vec::new();
        for (index, dir) in HostProvider::folders(turn).into_iter().enumerate() {
            let text = dir.display().to_string();
            if !trusted.contains(&text) {
                trusted.push(text.clone());
            }
            if index > 0 && !add_dirs.contains(&text) {
                add_dirs.push(text);
            }
        }
        let dir = guard_dir.ok_or_else(|| {
            TurnError::Said("read-only agy turn requires a verified guard folder".into())
        })?;
        AgyGuardDir::verify(dir)?;
        let text = dir.display().to_string();
        if !trusted.contains(&text) {
            trusted.push(text.clone());
        }
        if let Ok(real) = prw_types::hostpath::HostPath::canonical(dir) {
            let real_text = real.display().to_string();
            if !trusted.contains(&real_text) {
                trusted.push(real_text);
            }
        }
        if !add_dirs.contains(&text) {
            add_dirs.push(text);
        }
        settings.insert("trustedWorkspaces".into(), json!(trusted));
        settings.insert("permissions".into(), json!({"deny": AGY_READ_ONLY_DENY}));
    }
    if let Some(orchestrator) = &turn.flags.orchestrator {
        settings.insert("orchestrator".into(), orchestrator.clone());
    }
    settings.insert("useG1Credits".into(), json!(turn.use_credits));
    let mut args = vec![
        "-p".into(),
        turn.prompt.into(),
        "--output-format".into(),
        "json".into(),
        "--print-timeout".into(),
        timeout,
        "--disable-slash-commands".into(),
        "--sandbox".into(),
        "--settings".into(),
        Value::Object(settings).to_string(),
    ];
    for dir in add_dirs {
        args.push("--add-dir".into());
        args.push(dir);
    }
    for (flag, value) in [
        ("--model", turn.flags.model.as_str()),
        ("--effort", turn.flags.effort.as_str()),
    ] {
        if !value.is_empty() {
            args.push(flag.into());
            args.push(value.into());
        }
    }
    Ok(args)
}

fn read() -> Result<Plan, PlanError> {
    let started = Instant::now();
    let limit = limit();
    let (address, token, kind) = if let Some(address) = TestEnv::var("PRW_PLAN_ADDRESS") {
        (
            address,
            TestEnv::var("PRW_PLAN_TOKEN").unwrap_or_default(),
            TestEnv::var(TYPE_STAND_IN).filter(|kind| !kind.is_empty()),
        )
    } else {
        let (token, kind) = login(limit)?;
        (ADDRESS.to_string(), token, kind)
    };
    let client = Client::builder()
        .https_only(!HttpBody::is_loopback_http(&address))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(
            limit
                .saturating_sub(started.elapsed())
                .max(Duration::from_millis(1)),
        )
        .build()
        .map_err(|_| PlanError::NoNetwork)?;
    let answer = client
        .get(address)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("User-Agent", USER_AGENT)
        .send()
        .map_err(|_| PlanError::NoNetwork)?;
    if answer.status().as_u16() == 429 {
        let asked = answer
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| retry_after(value, clock::now()));
        return Err(PlanError::Limited {
            until: asked.map(|until| {
                until.clamp(clock::now() + SHORTEST_WAIT, clock::now() + LONGEST_WAIT)
            }),
        });
    }
    if !answer.status().is_success() {
        let status = answer.status().as_u16();
        if matches!(status, 402 | 403) {
            let body = HttpBody::read_text(answer, httpbody::OAUTH_LIMIT).ok();
            if let Some(why) = subscription_refusal(status, body.as_deref(), kind.as_deref()) {
                return Err(PlanError::SubscriptionEnded(why));
            }
        }
        return Err(PlanError::Http(status));
    }
    let text = HttpBody::read_text(answer, httpbody::OAUTH_LIMIT).map_err(|why| match why {
        BodyError::TooLarge { .. } => PlanError::AnswerChanged,
        BodyError::Read(_) => PlanError::NoNetwork,
    })?;
    let body: Value = serde_json::from_str(&text).map_err(|_| PlanError::AnswerChanged)?;
    parse(&body, kind).ok_or(PlanError::AnswerChanged)
}

fn subscription_refusal(status: u16, body: Option<&str>, kind: Option<&str>) -> Option<String> {
    if status == 402 {
        return Some("Claude subscription payment is required".into());
    }
    if let Some(text) = body {
        let low = text.to_ascii_lowercase().replace('’', "'");
        if low.contains("subscription")
            && (low.contains("ended")
                || low.contains("inactive")
                || low.contains("expired")
                || low.contains("canceled")
                || low.contains("cancelled")
                || low.contains("past due")
                || low.contains("past_due")
                || low.contains("can't use")
                || low.contains("cannot use")
                || low.contains("not active"))
            || low.contains("payment_required")
            || low.contains("billing")
        {
            return Some("Claude subscription is inactive".into());
        }
    }
    if status == 403
        && kind.is_some_and(|k| {
            matches!(
                k.trim().to_ascii_lowercase().as_str(),
                "free" | "none" | "inactive" | "canceled" | "cancelled" | "expired"
            )
        })
    {
        return Some("Claude subscription is inactive".into());
    }
    None
}

fn retry_after(value: &str, now: i64) -> Option<i64> {
    let value = value.trim();
    value
        .parse::<i64>()
        .ok()
        .map(|seconds| now + seconds)
        .or_else(|| {
            chrono::DateTime::parse_from_rfc2822(value)
                .ok()
                .map(|date| date.timestamp())
        })
}

fn limit() -> Duration {
    std::env::var(LIMIT_STAND_IN)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(LIMIT, Duration::from_millis)
}

fn login(limit: Duration) -> Result<(String, Option<String>), PlanError> {
    let stored = secret_store_item(limit).or_else(credentials_file);
    let stored = stored.as_deref();
    stored
        .and_then(token_in)
        .map(|token| (token, stored.and_then(kind_in)))
        .ok_or(PlanError::NotLoggedIn)
}

#[cfg(target_os = "macos")]
fn secret_store_item(limit: Duration) -> Option<String> {
    let command = TestEnv::var("PRW_SECURITY_COMMAND")
        .filter(|program| !program.is_empty())
        .unwrap_or_else(|| "/usr/bin/security".into());
    security_item(&command, limit)
}

#[cfg(target_os = "macos")]
fn security_item(command: &str, limit: Duration) -> Option<String> {
    use std::io::Read;
    let mut child = std::process::Command::new(command)
        .args(["find-generic-password", "-s", ENTRY, "-w"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                if let Err(why) = child.kill() {
                    tracing::debug!(%why, "could not kill security command");
                }
                if let Err(why) = child.wait() {
                    tracing::debug!(%why, "could not wait for security command");
                }
                return None;
            }
        }
    };
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    status.success().then_some(text)
}

#[cfg(not(target_os = "macos"))]
fn secret_store_item(_limit: Duration) -> Option<String> {
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    keyring::Entry::new(ENTRY, &user)
        .and_then(|entry| entry.get_password())
        .ok()
}

fn credentials_file() -> Option<String> {
    let dir = prw_core::claude::folder()?;
    std::fs::read_to_string(dir.join(".credentials.json")).ok()
}

fn token_in(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let found = if raw.starts_with('{') {
        serde_json::from_str::<Value>(raw).ok()?["claudeAiOauth"]["accessToken"]
            .as_str()
            .map(String::from)
    } else {
        Some(raw.to_string())
    };
    found.filter(|token| !token.is_empty())
}

fn kind_in(raw: &str) -> Option<String> {
    word(&serde_json::from_str::<Value>(raw.trim()).ok()?["claudeAiOauth"])
}

fn word(oauth: &Value) -> Option<String> {
    let kind = oauth["subscriptionType"]
        .as_str()
        .filter(|kind| !kind.is_empty())?;
    let times = oauth["rateLimitTier"]
        .as_str()
        .and_then(|tier| tier.rsplit('_').next())
        .filter(|last| {
            last.strip_suffix('x')
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        });
    Some(match (kind, times) {
        ("max", Some("20x")) => "ultra".to_string(),
        ("max", Some("5x")) => "max".to_string(),
        (_, Some(x)) => format!("{kind} {x}"),
        (_, None) => kind.to_string(),
    })
}

#[cfg(test)]
#[path = "tests/provider.rs"]
mod tests;
