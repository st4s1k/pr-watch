use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const DOCKER_LIMIT: Duration = Duration::from_secs(5);
const READ_TRIES: u32 = 5;
const READ_WAIT: Duration = Duration::from_millis(200);

use serde_json::{json, Map, Value};

use super::EnvError;
use crate::cli::Cli;
use crate::filelock::FileLock;
use prw_types::computer::Computer;
use prw_types::conversationid::ConversationId;
use prw_types::statedir::StateDir;

pub const MARKS: [&str; 24] = [
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "AI_AGENT",
    "ANTIGRAVITY_AGENT",
    "ANTIGRAVITY_AGENTAPI_EXE",
    "ANTIGRAVITY_APP_DATA_DIR",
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
    let hex: String = bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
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
    endpoint_with("docker", &name, DOCKER_LIMIT)
}

pub fn trust(folder: &Path) -> Result<(), EnvError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let home = Computer::user_dir().ok_or(EnvError::NoUserHome)?;
    let file = home.join(".claude.json");
    let lock_path = home.join(".claude.json.prw.lock");
    let _lock = FileLock::wait(&lock_path).map_err(|why| EnvError::CannotWrite {
        path: lock_path.clone(),
        why: std::io::Error::other(why.to_string()),
    })?;
    let mut kept = read_claude_json(&file)?;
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
    let temp = file.with_extension(format!(
        "json.prw.{}.{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&temp, kept.to_string())
        .and_then(|()| keep_permissions(&file, &temp))
        .and_then(|()| fs::rename(&temp, &file))
        .map_err(|why| {
            let _ = fs::remove_file(&temp);
            EnvError::CannotWrite { path: file, why }
        })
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

fn keep_permissions(existing: &Path, temp: &Path) -> std::io::Result<()> {
    if let Ok(meta) = fs::metadata(existing) {
        return fs::set_permissions(temp, meta.permissions());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(temp, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/env.rs"]
mod tests;
