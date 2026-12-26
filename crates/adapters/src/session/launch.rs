use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::collections::BTreeMap;
use std::fs::{DirEntry, Metadata};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use prw_core::session::env;
use prw_core::session::last::LastScreens;
use prw_core::session::start::{bin_dir, host_exe_name, Job, Setup, READY};
use prw_core::session::{Life, StartError};

use super::client::Client;
use super::endpoint::{Endpoint, SOCKET_PATH_MAX};
use super::host::EAGAIN_EXIT;
use super::launchd::{self, Label, Launchctl, Launchd, Outcome, RealLaunchctl, Spec};
use prw_core::log;
use prw_core::processgroup::ProcessGroup;

pub struct Launch<'a> {
    state: &'a StateDir,
    host: Option<PathBuf>,
    launchctl: Option<Arc<dyn Launchctl>>,
    ready: Duration,
}

impl<'a> Launch<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        let launchctl: Option<Arc<dyn Launchctl>> =
            launchd::allowed().then(|| Arc::new(RealLaunchctl) as Arc<dyn Launchctl>);
        Self {
            state,
            host: None,
            launchctl,
            ready: READY,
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

    #[cfg(all(test, unix))]
    #[must_use]
    pub(crate) fn within(mut self, ready: Duration) -> Self {
        self.ready = ready;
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

    pub fn sweep_host_copies(&self) -> usize {
        if !cfg!(windows) {
            return 0;
        }
        self.host_beside()
            .map_or(0, |beside| Self::sweep_copies(&self.copies(), &beside))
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
        if let Some(path) = Endpoint::new(self.state).unaddressable(id.as_str()) {
            return Err(StartError::SocketPathTooLong {
                len: path.as_os_str().len(),
                max: SOCKET_PATH_MAX,
                path: path.display().to_string(),
            });
        }
        if Life::of(&Client::new(self.state).info(id)) != Life::Gone {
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
        crate::handles::Handles::uninherit_std();
        let mut child = host.spawn().map_err(StartError::HostNotStarted)?;
        let ends = Instant::now() + self.ready;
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
        let host_pid = child.id();
        if let Err(why) = child.kill() {
            tracing::debug!(host_pid, %why, "could not kill timed-out host");
        }
        ProcessGroup::force(host_pid);
        if let Err(why) = child.wait() {
            tracing::debug!(host_pid, %why, "could not wait for timed-out host");
        }
        self.clean_timed_out(id, host_pid);
        Err(StartError::HostSilent(self.ready))
    }

    fn clean_timed_out(&self, id: &SessionId, host_pid: u32) {
        let endpoint = Endpoint::new(self.state);
        let meta_path = endpoint.meta(id.as_str());
        if let Ok(text) = std::fs::read_to_string(&meta_path) {
            if let Ok(meta) = serde_json::from_str::<serde_json::Value>(&text) {
                if meta["host_pid"].as_u64() == Some(u64::from(host_pid)) {
                    if let Some(pid) = meta["pid"].as_u64().and_then(|p| u32::try_from(p).ok()) {
                        ProcessGroup::force(pid);
                    }
                    Endpoint::remove_if_present(&meta_path);
                }
            }
        }
        endpoint.forget(id.as_str());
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
    fn copies(&self) -> PathBuf {
        self.state.join("hosts")
    }

    fn host_beside(&self) -> Result<PathBuf, StartError> {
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
        Ok(beside)
    }

    fn host_exe(&self) -> Result<PathBuf, StartError> {
        let beside = self.host_beside()?;
        if !cfg!(windows) {
            return Ok(beside);
        }
        Self::host_copy(&self.copies(), &beside)
    }

    fn copy_folder_name(source: &Metadata) -> String {
        let made = source
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_nanos());
        format!("{}-{}-{made}", env!("CARGO_PKG_VERSION"), source.len())
    }

    fn sweep_copies(folder: &Path, source: &Path) -> usize {
        let Ok(found) = std::fs::metadata(source) else {
            return 0;
        };
        let own = folder.join(Self::copy_folder_name(&found));
        for path in Self::inside(&own).map(|entry| entry.path()) {
            if path.extension().is_some_and(|ext| ext == "part") {
                Endpoint::remove_if_present(&path);
            }
        }
        Self::inside(folder)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .filter(|path| *path != own && Self::delete_copy(path).is_ok())
            .count()
    }

    fn inside(folder: &Path) -> impl Iterator<Item = DirEntry> {
        std::fs::read_dir(folder).into_iter().flatten().flatten()
    }

    fn delete_copy(folder: &Path) -> std::io::Result<()> {
        for entry in std::fs::read_dir(folder)? {
            std::fs::remove_file(entry?.path())?;
        }
        std::fs::remove_dir(folder)
    }

    fn host_copy(folder: &Path, source: &Path) -> Result<PathBuf, StartError> {
        let found = std::fs::metadata(source).map_err(|why| StartError::Io {
            step: "the host program is not read",
            why,
        })?;
        let own = folder.join(Self::copy_folder_name(&found));
        std::fs::create_dir_all(&own).map_err(|why| StartError::Io {
            step: "the host copy folder is not made",
            why,
        })?;
        let name = source.file_name().unwrap_or_default().to_string_lossy();
        let copy = own.join(name.as_ref());
        let whole = || {
            std::fs::metadata(&copy).is_ok_and(|kept| kept.is_file() && kept.len() == found.len())
        };
        if whole() {
            return Ok(copy);
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let part = own.join(format!("{name}.{}-{stamp}.part", std::process::id()));
        let written = std::fs::copy(source, &part).and_then(|_| std::fs::rename(&part, &copy));
        Endpoint::remove_if_present(&part);
        match written {
            Ok(()) => Ok(copy),
            Err(_) if whole() => Ok(copy),
            Err(why) => Err(StartError::Io {
                step: "the host is not copied",
                why: std::io::Error::new(why.kind(), format!("{}: {why}", copy.display())),
            }),
        }
    }
}

#[cfg(test)]
#[path = "tests/launch.rs"]
mod tests;
