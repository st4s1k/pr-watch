use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prw_core::session::env;
use prw_core::session::last::LastScreens;
use prw_core::session::start::{bin_dir, Job, Setup};
use prw_core::session::StartError;

use super::client::Client;
use super::host::EAGAIN_EXIT;

const HOST: &str = "pr-watch-session";
const READY: Duration = Duration::from_secs(60);

pub struct Launch<'a> {
    state: &'a StateDir,
}

impl<'a> Launch<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn start(
        &self,
        id: &SessionId,
        job: &Job,
        setup: &Setup,
        command: &[String],
    ) -> Result<(), StartError> {
        if command.is_empty() {
            return Err(StartError::NoCommand);
        }
        if Client::new(self.state).info(id).is_ok() {
            return Err(StartError::AlreadyRunning(id.to_string()));
        }
        let mut host = Command::new(self.host_exe()?);
        env::quiet(&mut host);
        host.arg(id.as_str())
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
        let mut child = host.spawn().map_err(StartError::HostNotStarted)?;
        let ends = Instant::now() + READY;
        while Instant::now() < ends {
            if Client::new(self.state).info(id).is_ok() {
                std::thread::spawn(move || child.wait());
                return Ok(());
            }
            if let Ok(Some(status)) = child.try_wait() {
                return Err(ended_at_once(
                    status,
                    LastScreens::new(self.state).of(id).as_ref(),
                ));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        Err(StartError::HostSilent(READY))
    }
}

fn ended_at_once(status: std::process::ExitStatus, last: Option<&serde_json::Value>) -> StartError {
    if status.code() == Some(i32::from(EAGAIN_EXIT)) {
        return StartError::HostNotStarted(eagain_error());
    }
    match last.and_then(|last| last["how"].as_str()) {
        Some(how) => StartError::EndedAtOnce(how.to_string()),
        None => StartError::HostEndedAtOnce(status.to_string()),
    }
}

#[cfg(unix)]
fn eagain_error() -> std::io::Error {
    std::io::Error::from_raw_os_error(libc::EAGAIN)
}

#[cfg(not(unix))]
fn eagain_error() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::WouldBlock,
        "resource temporarily unavailable",
    )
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

fn host_candidates(name: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(dir) = bin_dir() {
        dirs.push(dir);
    }
    if let Some(dev_home) = std::env::var_os("PR_WATCH_DEV_HOME").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(dev_home).join("bin"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(home).join(".pr-watch-dev/bin"));
    }
    if let Some(tools) = std::env::var_os("PR_WATCH_TOOLS").filter(|v| !v.is_empty()) {
        if let Some(repo) = PathBuf::from(tools).parent() {
            dirs.push(repo.join("target/release"));
            dirs.push(repo.join("target/debug"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(6) {
            let release = ancestor.join("target/release");
            if release.is_dir() {
                dirs.push(release);
            }
            let debug = ancestor.join("target/debug");
            if debug.is_dir() {
                dirs.push(debug);
            }
        }
    }
    dirs.into_iter().map(|dir| dir.join(name)).collect()
}

impl Launch<'_> {
    fn host_exe(&self) -> Result<PathBuf, StartError> {
        let name = format!("{HOST}{}", std::env::consts::EXE_SUFFIX);
        let Some(beside) = host_candidates(&name)
            .into_iter()
            .find(|path| path.is_file())
        else {
            return Err(StartError::HostMissing(name));
        };
        if !cfg!(windows) {
            return Ok(beside);
        }
        let own = self.state.join("hosts").join(env!("CARGO_PKG_VERSION"));
        std::fs::create_dir_all(&own).map_err(|why| StartError::Io {
            step: "the host copy folder is not made",
            why,
        })?;
        let copy = own.join(&name);
        if !copy.exists() {
            std::fs::copy(&beside, &copy).map_err(|why| StartError::Io {
                step: "the host is not copied",
                why,
            })?;
        }
        Ok(copy)
    }
}

#[cfg(all(test, unix))]
#[path = "tests/launch.rs"]
mod tests;
