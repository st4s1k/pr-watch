//! Starting a host: the detached launch, never a child of the process that asked, and the wait until its socket
//! answers.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use crate::error::Error;
use crate::statedir::StateDir;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::client::Client;
use super::env;
use super::last::LastScreens;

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

/// The start of a session's host in one state folder.
pub struct Launch<'a> {
    state: &'a StateDir,
}

impl<'a> Launch<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// Starts `command` as session `id` in a host of its own, and returns once the host answers.
    pub fn start(
        &self,
        id: &str,
        job: &Job,
        setup: &Setup,
        command: &[String],
    ) -> Result<(), Error> {
        if command.is_empty() {
            return Err(Error::NoCommand);
        }
        if Client::new(self.state).info(id).is_ok() {
            return Err(Error::AlreadyRunning(id.to_string()));
        }
        let mut host = Command::new(self.host_exe()?);
        env::quiet(&mut host);
        host.arg(id)
            .args(["--state-dir"])
            .arg(self.state)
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
        let mut child = host.spawn().map_err(Error::HostNotStarted)?;
        let ends = Instant::now() + READY;
        while Instant::now() < ends {
            if Client::new(self.state).info(id).is_ok() {
                return Ok(());
            }
            if let Ok(Some(status)) = child.try_wait() {
                return Err(ended_at_once(status, LastScreens::new(self.state).of(id)));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        Err(Error::HostSilent(READY))
    }
}

/// What an early end says: how the session's program ended when the host kept it, else the host's own status.
fn ended_at_once(status: std::process::ExitStatus, last: Option<serde_json::Value>) -> Error {
    match last.as_ref().and_then(|last| last["how"].as_str()) {
        Some(how) => Error::EndedAtOnce(how.to_string()),
        None => Error::HostEndedAtOnce(status.to_string()),
    }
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

impl Launch<'_> {
    /// The host program next to this one. On Windows a running .exe cannot be overwritten, so each version's host runs
    /// from its own copy (`hosts/<version>/`) and an update never waits for a session.
    fn host_exe(&self) -> Result<PathBuf, Error> {
        let name = format!("{HOST}{}", std::env::consts::EXE_SUFFIX);
        let beside = std::env::current_exe()?.with_file_name(&name);
        if !beside.exists() {
            return Err(Error::HostMissing(name));
        }
        if !cfg!(windows) {
            return Ok(beside);
        }
        let own = self.state.join("hosts").join(env!("CARGO_PKG_VERSION"));
        std::fs::create_dir_all(&own)?;
        let copy = own.join(&name);
        if !copy.exists() {
            std::fs::copy(&beside, &copy)?;
        }
        Ok(copy)
    }
}

#[cfg(all(test, unix))]
#[path = "tests/start.rs"]
mod tests;
