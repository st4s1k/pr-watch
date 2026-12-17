use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use prw_core::session::env;
use prw_core::session::last::LastScreens;
use prw_core::session::start::{bin_dir, host_exe_name, Job, Setup};
use prw_core::session::StartError;

use super::client::Client;
use super::host::EAGAIN_EXIT;
use super::launchd::{self, Label, Launchctl, Launchd, Outcome, RealLaunchctl, Spec};
use prw_core::log;

const READY: Duration = Duration::from_secs(60);

pub struct Launch<'a> {
    state: &'a StateDir,
    host: Option<PathBuf>,
    launchctl: Option<Arc<dyn Launchctl>>,
}

impl<'a> Launch<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        let launchctl: Option<Arc<dyn Launchctl>> =
            launchd::allowed().then(|| Arc::new(RealLaunchctl) as Arc<dyn Launchctl>);
        Self {
            state,
            host: None,
            launchctl,
        }
    }

    #[must_use]
    pub fn with_host(mut self, host: PathBuf) -> Self {
        self.host = Some(host);
        self
    }

    #[must_use]
    pub fn with_launchctl(mut self, launchctl: Option<Arc<dyn Launchctl>>) -> Self {
        self.launchctl = launchctl;
        self
    }

    pub fn leave_launchd(&self, id: &SessionId) {
        if let Some(launchctl) = &self.launchctl {
            Launchd::new(&**launchctl, self.folder()).forget(&Label::of(self.state, id));
        }
    }

    pub fn sweep_launchd_files(&self) -> usize {
        self.launchctl.as_ref().map_or(0, |launchctl| {
            Launchd::new(&**launchctl, self.folder()).sweep(READY * 2)
        })
    }

    fn folder(&self) -> PathBuf {
        self.state.join("launchd")
    }

    fn through_launchd(
        &self,
        launchctl: &dyn Launchctl,
        id: &SessionId,
        job: &Job,
        setup: &Setup,
        command: &[String],
    ) -> Result<bool, StartError> {
        let program = self.host_exe()?;
        let dir = match &setup.dir {
            Some(dir) => dir.clone(),
            None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")),
        };
        let mut carried: BTreeMap<String, String> = std::env::vars().collect();
        carried.extend(
            env::QUIET
                .iter()
                .map(|(name, value)| ((*name).to_string(), (*value).to_string())),
        );
        carried.extend(setup.env.iter().cloned());
        for name in &setup.unset {
            carried.remove(name);
        }
        let carried: Vec<(String, String)> = carried.into_iter().collect();
        let mut args = vec![
            id.to_string(),
            "--state-dir".to_string(),
            self.state.display().to_string(),
        ];
        args.extend(
            [
                "--job", job.job, "--ticket", job.ticket, "--pr", job.pr, "--",
            ]
            .map(String::from),
        );
        args.extend(command.iter().cloned());
        let label = Label::of(self.state, id);
        let spec = Spec {
            label: &label,
            program: &program,
            args: &args,
            dir: &dir,
            env: &carried,
        };
        let outcome = Launchd::new(launchctl, self.folder())
            .start(&spec, READY, || Client::new(self.state).info(id).is_ok());
        match outcome {
            Outcome::Started => Ok(true),
            Outcome::Refused(why) => {
                log::action(&format!(
                    "host {id}: launchd refused ({why}); started directly"
                ));
                Ok(false)
            }
            Outcome::Ended(code) => Err(ended_with(
                code,
                LastScreens::new(self.state).of(id).as_ref(),
            )),
            Outcome::Silent => Err(StartError::HostSilent(READY)),
        }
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
        if let Some(launchctl) = &self.launchctl {
            if self.through_launchd(&**launchctl, id, job, setup, command)? {
                return Ok(());
            }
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
    ended_by(status.code(), &status.to_string(), last)
}

fn ended_with(code: Option<i32>, last: Option<&serde_json::Value>) -> StartError {
    let said = code.map_or_else(
        || "its job ended".to_string(),
        |code| format!("exit status: {code}"),
    );
    ended_by(code, &said, last)
}

fn ended_by(code: Option<i32>, said: &str, last: Option<&serde_json::Value>) -> StartError {
    if code == Some(i32::from(EAGAIN_EXIT)) {
        return StartError::HostNotStarted(eagain_error());
    }
    match last.and_then(|last| last["how"].as_str()) {
        Some(how) => StartError::EndedAtOnce(how.to_string()),
        None => StartError::HostEndedAtOnce(said.to_string()),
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

impl Launch<'_> {
    fn host_exe(&self) -> Result<PathBuf, StartError> {
        let name = host_exe_name();
        let beside = match &self.host {
            Some(path) => path.clone(),
            None => bin_dir()
                .map_err(|why| StartError::Io {
                    step: "the host program is not found",
                    why,
                })?
                .join(&name),
        };
        if !beside.is_file() {
            return Err(StartError::HostMissing(name));
        }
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
