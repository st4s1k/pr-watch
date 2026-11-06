//! Starting a host: the detached launch, never a child of the process that asked, and the wait until its socket
//! answers.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::client;

/// What a session is for, as `prw sessions` shows it.
#[derive(Default)]
pub struct Job<'a> {
    pub job: &'a str,
    pub ticket: &'a str,
    pub pr: &'a str,
}

/// How the session's program is run: in which folder, with which environment added and removed.
#[derive(Default)]
pub struct Setup {
    pub dir: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub unset: Vec<String>,
}

const HOST: &str = "pr-watch-session";
const READY: Duration = Duration::from_secs(60);

/// Starts `command` as session `id` in a host of its own, and returns once the host answers.
pub fn run(
    state_dir: &Path,
    id: &str,
    job: &Job,
    setup: &Setup,
    command: &[String],
) -> Result<(), String> {
    if command.is_empty() {
        return Err("prw host needs a command after --".into());
    }
    if client::info(state_dir, id).is_ok() {
        return Err(format!("session {id} is running"));
    }
    let mut host = Command::new(host_exe(state_dir)?);
    host.arg(id)
        .args(["--state-dir"])
        .arg(state_dir)
        .args([
            "--job", job.job, "--ticket", job.ticket, "--pr", job.pr, "--",
        ])
        .args(command)
        .envs(setup.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for name in &setup.unset {
        host.env_remove(name);
    }
    if let Some(dir) = &setup.dir {
        host.current_dir(dir);
    }
    detach(&mut host);
    let mut child = host
        .spawn()
        .map_err(|why| format!("the host does not start: {why}"))?;
    let ends = Instant::now() + READY;
    while Instant::now() < ends {
        if client::info(state_dir, id).is_ok() {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "the host ended at once ({status}); its reason is in the log"
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(format!("the host did not answer within {READY:?}"))
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

/// The host program next to this one. On Windows a running .exe cannot be overwritten, so each version's host runs
/// from its own copy (`hosts/<version>/`) and an update never waits for a session.
fn host_exe(state_dir: &Path) -> Result<PathBuf, String> {
    let name = format!("{HOST}{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe()
        .map_err(|why| why.to_string())?
        .with_file_name(&name);
    if !beside.exists() {
        return Err(format!("{name} is not next to prw"));
    }
    if !cfg!(windows) {
        return Ok(beside);
    }
    let own = state_dir.join("hosts").join(env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(&own).map_err(|why| why.to_string())?;
    let copy = own.join(&name);
    if !copy.exists() {
        std::fs::copy(&beside, &copy).map_err(|why| why.to_string())?;
    }
    Ok(copy)
}
