//! What a session's program needs from the outside, made for it at each start: where claude is, a Docker config of its
//! own with the current context's host, and the folder trusted so no dialog waits.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};

use crate::statedir::StateDir;
use crate::{home, programs};

/// Where claude lives when it is not on PATH (under your home folder, and Homebrew's place).
const PLACES: [&str; 3] = [
    ".local/bin/claude",
    ".claude/local/claude",
    ".npm-global/bin/claude",
];

/// Variables that mark a process as run by a Claude Code session: never passed on to a new one.
pub const MARKS: [&str; 14] = [
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "AI_AGENT",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SSE_PORT",
    "TMUX",
    "TMUX_PANE",
];

/// What keeps Claude Code from sending usage data, error reports or survey answers. Every `claude` PR Watch starts gets
/// these; no setting turns them off.
pub const QUIET: [(&str, &str); 6] = [
    ("DISABLE_TELEMETRY", "1"),
    ("DISABLE_ERROR_REPORTING", "1"),
    ("DISABLE_FEEDBACK_COMMAND", "1"),
    ("DISABLE_BUG_COMMAND", "1"),
    ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "1"),
    ("DO_NOT_TRACK", "1"),
];

/// `command` with the `QUIET` variables set.
pub fn quiet(command: &mut Command) -> &mut Command {
    command.envs(QUIET)
}

/// A new Claude Code session id: a random UUID (version 4).
pub fn new_claude_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|why| format!("no random bytes: {why}"))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// The claude program: PATH first, then the places the installers use (`PRW_PLACES` replaces them, for tests).
pub fn claude() -> Result<PathBuf, String> {
    which::which("claude")
        .ok()
        .or_else(|| {
            if std::env::var_os("PRW_PLACES").is_some() {
                return programs::find("claude");
            }
            let (home, brew) = (home::user_dir(), Path::new("/opt/homebrew/bin/claude"));
            home.into_iter()
                .flat_map(|home| PLACES.map(|place| home.join(place)))
                .chain(std::iter::once(brew.to_path_buf()))
                .find(|place| place.is_file())
        })
        .ok_or_else(|| "claude is not installed: PR Watch's sessions run it".into())
}

/// A session's Docker settings, made in one state folder.
pub struct DockerEnv<'a> {
    state: &'a StateDir,
}

impl<'a> DockerEnv<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// A session's own Docker config, made from yours: `DOCKER_CONFIG` for it, and `DOCKER_HOST` from your current
    /// context (the config has none, so a pull never asks the desktop app for its data). Nothing when you have no Docker
    /// folder; your own `DOCKER_HOST` stays yours.
    pub fn vars(&self) -> Vec<(String, String)> {
        let source = std::env::var_os("DOCKER_CONFIG")
            .map(PathBuf::from)
            .or_else(|| home::user_dir().map(|home| home.join(".docker")))
            .filter(|folder| folder.is_dir());
        let Some(source) = source else {
            return Vec::new();
        };
        let yours: Value = fs::read_to_string(source.join("config.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let own = self.state.join("docker");
        let made = fs::create_dir_all(&own).and_then(|()| {
            fs::write(
                own.join("config.json"),
                config_for(&yours, &source).to_string(),
            )
        });
        if made.is_err() {
            return Vec::new();
        }
        let mut env = vec![("DOCKER_CONFIG".to_string(), own.display().to_string())];
        if std::env::var_os("DOCKER_HOST").is_none() {
            env.extend(endpoint(&yours).map(|host| ("DOCKER_HOST".to_string(), host)));
        }
        env
    }
}

/// The sessions' config.json from yours: no credsStore and no currentContext; on macOS, with saved logins, the
/// keychain's helper instead of the desktop app's; the plugins (compose, buildx) of your folder still found.
fn config_for(yours: &Value, source: &Path) -> Value {
    let mut config: Map<String, Value> = yours.as_object().cloned().unwrap_or_default();
    config.remove("credsStore");
    config.remove("currentContext");
    let logins = yours["auths"].as_object().is_some_and(|a| !a.is_empty())
        || yours["credHelpers"]
            .as_object()
            .is_some_and(|a| !a.is_empty());
    if cfg!(target_os = "macos") && logins {
        config.insert("credsStore".into(), json!("osxkeychain"));
        if let Some(helpers) = yours["credHelpers"].as_object() {
            let fixed: Map<String, Value> = helpers
                .iter()
                .map(|(host, helper)| {
                    let helper = if helper == "desktop" {
                        json!("osxkeychain")
                    } else {
                        helper.clone()
                    };
                    (host.clone(), helper)
                })
                .collect();
            config.insert("credHelpers".into(), Value::Object(fixed));
        }
    }
    let mut plugins = yours["cliPluginsExtraDirs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    plugins.push(json!(source.join("cli-plugins").display().to_string()));
    config.insert("cliPluginsExtraDirs".into(), Value::Array(plugins));
    Value::Object(config)
}

/// The Docker host of your current context (`DOCKER_CONTEXT`, else the config's `currentContext`); none for the
/// default one or one docker cannot read.
fn endpoint(yours: &Value) -> Option<String> {
    let name = std::env::var("DOCKER_CONTEXT")
        .ok()
        .or_else(|| yours["currentContext"].as_str().map(str::to_string))
        .filter(|name| !name.is_empty() && name != "default")?;
    let out = Command::new("docker")
        .args([
            "context",
            "inspect",
            "--format",
            "{{.Endpoints.docker.Host}}",
            &name,
        ])
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|host| !host.is_empty())
}

/// Marks `folder` as trusted in Claude Code's `~/.claude.json`, so its dialog never waits in a hidden terminal. Its
/// real path is marked too (Claude Code keys by the folder it sees).
pub fn trust(folder: &Path) -> Result<(), String> {
    let home = home::user_dir().ok_or("the home folder is not known")?;
    let file = home.join(".claude.json");
    let mut kept: Value = fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let real = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    for path in [folder, real.as_path()] {
        let project = &mut kept["projects"][path.to_string_lossy().as_ref()];
        if !project.is_object() {
            *project = json!({});
        }
        project["hasTrustDialogAccepted"] = json!(true);
        project["hasCompletedProjectOnboarding"] = json!(true);
    }
    let temp = file.with_extension("json.prw");
    fs::write(&temp, kept.to_string())
        .and_then(|()| fs::rename(&temp, &file))
        .map_err(|why| format!("{} cannot be written: {why}", file.display()))
}
