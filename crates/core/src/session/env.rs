use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

const DOCKER_LIMIT: Duration = Duration::from_secs(5);
const READ_TRIES: u32 = 5;
const READ_WAIT: Duration = Duration::from_millis(200);

use serde_json::{json, Map, Value};

use super::agentancestor::AgentAncestor;
#[cfg(all(test, unix))]
use super::agentancestor::{KernelRead, PathRead};
use super::EnvError;
use crate::cli::Cli;
use crate::filelock::FileLock;
use crate::safefile::SafeFile;
use crate::sessionskills::SessionSkills;
use prw_types::computer::Computer;
use prw_types::conversationid::ConversationId;
use prw_types::statedir::StateDir;

pub const MARKS: [&str; 25] = [
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "AI_AGENT",
    "ANTIGRAVITY_AGENT",
    "ANTIGRAVITY_AGENTAPI_EXE",
    "ANTIGRAVITY_APP_DATA_DIR",
    "ANTIGRAVITY_CLI_ALIAS",
    "ANTIGRAVITY_CONVERSATION_ID",
    "ANTIGRAVITY_CSRF_TOKEN",
    "ANTIGRAVITY_LS_ADDRESS",
    "ANTIGRAVITY_LS_VERSION",
    "ANTIGRAVITY_PROJECT_ID",
    "ANTIGRAVITY_SOURCE_METADATA",
    "ANTIGRAVITY_TRAJECTORY_ID",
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

pub const AGENT_SESSION_MARKS: [&str; 11] = [
    "PR_WATCH_BACKGROUND",
    "PRW_SESSION_KIND",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "AI_AGENT",
    "ANTIGRAVITY_AGENT",
    "ANTIGRAVITY_CLI_ALIAS",
    "ANTIGRAVITY_CONVERSATION_ID",
    "ANTIGRAVITY_TRAJECTORY_ID",
];

const TEST_IGNORE_ANCESTORS: &str = "PRW_TEST_IGNORE_AGENT_ANCESTORS";

pub use prw_processes::{Process, Processes};

pub fn has_agent_session_mark() -> bool {
    AGENT_SESSION_MARKS
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| !value.trim().is_empty()))
}

pub fn has_agent_ancestor_in(pid: u32, processes: &Processes) -> bool {
    AgentAncestor::has_for(&[], &[], pid, processes)
}

pub fn has_agent_ancestor_in_with_peers(pid: u32, peers: &[u32], processes: &Processes) -> bool {
    AgentAncestor::has_for(&[], peers, pid, processes)
}

pub fn in_agent_session_in(pid: u32, processes: &Processes) -> bool {
    has_agent_session_mark() || has_agent_ancestor_in(pid, processes)
}

pub fn in_agent_session_for(pid: u32, peers: &[u32], processes: &Processes) -> bool {
    has_agent_session_mark() || has_agent_ancestor_in_with_peers(pid, peers, processes)
}

pub fn in_agent_session() -> bool {
    has_agent_session_mark() || has_agent_ancestor()
}

fn ignore_agent_ancestors_in_test() -> bool {
    ignore_agent_ancestors_when(cfg!(any(test, debug_assertions)))
}

fn ignore_agent_ancestors_when(allowed: bool) -> bool {
    allowed && std::env::var(TEST_IGNORE_ANCESTORS).is_ok_and(|value| !value.trim().is_empty())
}

fn has_agent_ancestor() -> bool {
    if ignore_agent_ancestors_in_test() {
        return false;
    }
    AgentAncestor::current()
}

pub fn clear_agent_session_marks() {
    for key in AGENT_SESSION_MARKS {
        std::env::remove_var(key);
    }
}

pub fn clear_marks() {
    for key in MARKS {
        std::env::remove_var(key);
    }
}

pub const QUIET: [(&str, &str); 7] = [
    ("DISABLE_TELEMETRY", "1"),
    ("DISABLE_ERROR_REPORTING", "1"),
    ("DISABLE_FEEDBACK_COMMAND", "1"),
    ("DISABLE_BUG_COMMAND", "1"),
    ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "1"),
    ("DO_NOT_TRACK", "1"),
    ("CLAUDE_CODE_ENABLE_CFC", "0"),
];

pub fn quiet(command: &mut Command) -> &mut Command {
    command.envs(QUIET)
}

pub fn claude_command() -> Result<Command, EnvError> {
    let mut command = Command::new(claude()?);
    quiet(&mut command);
    Ok(command)
}

pub fn new_claude_id() -> Result<ConversationId, EnvError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes
        .iter()
        .fold(String::with_capacity(32), |mut out, byte| {
            out.push(HEX[usize::from(byte >> 4)]);
            out.push(HEX[usize::from(byte & 0x0f)]);
            out
        });
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
    .parse()?)
}

pub fn claude() -> Result<PathBuf, EnvError> {
    Cli::Claude.program()
}

pub struct DockerEnv<'a> {
    state: &'a StateDir,
}

impl<'a> DockerEnv<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn vars(&self) -> Vec<(String, String)> {
        let source = std::env::var_os("DOCKER_CONFIG")
            .map(PathBuf::from)
            .or_else(|| Computer::user_dir().map(|home| home.join(".docker")))
            .filter(|folder| folder.is_dir());
        let Some(source) = source else {
            return Vec::new();
        };
        let yours = config_in(&source);
        let own = self.state.join("docker");
        if SafeFile::create_private_dir(&own).is_err() {
            return Vec::new();
        }
        let made = SafeFile::write_private(
            &own.join("config.json"),
            config_for(&yours, &source).to_string().as_bytes(),
        );
        if made.is_err() {
            return Vec::new();
        }
        let mut env = vec![("DOCKER_CONFIG".to_string(), own.display().to_string())];
        if std::env::var_os("DOCKER_HOST").is_none() {
            env.extend(endpoint(&yours).map(|host| ("DOCKER_HOST".to_string(), host)));
        }
        env
    }

    pub fn stand_in(&self) -> Option<PathBuf> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let yours = std::env::var_os("DOCKER_CONFIG")
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from);
        let home = Computer::user_dir().map(|home| home.join(".docker"));
        let configs: Vec<PathBuf> = yours.into_iter().chain(home).collect();
        let keychain = crate::programs::find("docker-credential-osxkeychain");
        stand_in_from(&configs, self.state, keychain.as_deref())
    }
}

fn stand_in_from(
    configs: &[PathBuf],
    state: &StateDir,
    keychain: Option<&Path>,
) -> Option<PathBuf> {
    let keychain = keychain?;
    if !configs
        .iter()
        .any(|folder| names_desktop(&config_in(folder)))
    {
        return None;
    }
    let folder = state.join("docker-bin");
    let link = folder.join("docker-credential-desktop");
    if !SessionSkills::link_to(&link, keychain) {
        SafeFile::place(&link, |temp| SessionSkills::symlink(keychain, temp)).ok()?;
    }
    Some(folder)
}

fn names_desktop(config: &Value) -> bool {
    config["credsStore"] == "desktop"
        || config["credHelpers"]
            .as_object()
            .is_some_and(|helpers| helpers.values().any(|helper| helper == "desktop"))
}

fn config_in(folder: &Path) -> Value {
    fs::read_to_string(folder.join("config.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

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

fn endpoint_with(program: &str, name: &str, limit: Duration) -> Option<String> {
    let mut command = Command::new(program);
    command.args([
        "context",
        "inspect",
        "--format",
        "{{.Endpoints.docker.Host}}",
        name,
    ]);
    crate::process::run(command, "docker", limit)
        .ok()
        .map(|reply| reply.out.trim().to_string())
        .filter(|host| !host.is_empty())
}

fn endpoint(yours: &Value) -> Option<String> {
    let name = std::env::var("DOCKER_CONTEXT")
        .ok()
        .or_else(|| yours["currentContext"].as_str().map(str::to_string))
        .filter(|name| !name.is_empty() && name != "default")?;
    let docker = crate::programs::find("docker")?;
    endpoint_with(docker.to_str()?, &name, DOCKER_LIMIT)
}

pub fn trust(folder: &Path) -> Result<(), EnvError> {
    let home = Computer::user_dir().ok_or(EnvError::NoUserHome)?;
    let file = home.join(".claude.json");
    let lock_path = home.join(".claude.json.prw.lock");
    let _lock = FileLock::wait(&lock_path).map_err(|why| EnvError::CannotWrite {
        path: lock_path.clone(),
        why: std::io::Error::other(why.to_string()),
    })?;
    let mut kept = read_claude_json(&file)?;
    let real = prw_types::hostpath::HostPath::canonical_or(folder);
    for path in [folder, real.as_path()] {
        let project = &mut kept["projects"][path.to_string_lossy().as_ref()];
        if !project.is_object() {
            *project = json!({});
        }
        project["hasTrustDialogAccepted"] = json!(true);
        project["hasCompletedProjectOnboarding"] = json!(true);
    }
    SafeFile::write_private(&file, kept.to_string().as_bytes())
        .map_err(|why| EnvError::CannotWrite { path: file, why })
}

fn read_claude_json(file: &Path) -> Result<Value, EnvError> {
    let mut tries = 1;
    loop {
        let why = match fs::read_to_string(file) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
            Err(why) => why.to_string(),
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(good) if good.is_object() => return Ok(good),
                Ok(_) => "it is not a JSON object".to_string(),
                Err(why) => why.to_string(),
            },
        };
        if tries == READ_TRIES {
            return Err(EnvError::NotRead {
                path: file.to_path_buf(),
                why,
            });
        }
        tries += 1;
        std::thread::sleep(READ_WAIT);
    }
}

#[cfg(test)]
#[path = "tests/env.rs"]
mod tests;
