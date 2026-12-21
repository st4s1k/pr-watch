use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use prw_adapters::session::client::Client;
use prw_adapters::session::launch::Launch;
use prw_adapters::session::launchd::{Launchctl, RealLaunchctl};
use prw_core::session::env as session_env;
use prw_core::session::start::{Job, Setup};
use prw_core::session::StartError;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const MAX_SOCK_PATH_BYTES: usize = 103;

static REFUSED: AtomicBool = AtomicBool::new(false);

pub fn note_refusal(why: &std::io::Error) {
    if why.raw_os_error() == Some(libc::EAGAIN) {
        REFUSED.store(true, Ordering::Relaxed);
    }
}

pub trait Tmux {
    fn has(&self, name: &str) -> bool;
    fn check(&self, name: &str) -> Result<bool, crate::Error> {
        Ok(self.has(name))
    }
    fn start(&self, name: &str, command: &str);
    fn kill(&self, name: &str);
    fn list(&self) -> Vec<String>;
    fn listed(&self) -> Result<Vec<String>, crate::Error> {
        Ok(self.list())
    }
}

pub struct RealTmux;

impl RealTmux {
    pub fn take_refused() -> bool {
        REFUSED.swap(false, Ordering::Relaxed)
    }

    fn ask(args: &[&str]) -> bool {
        Command::new("tmux")
            .args(args)
            .env_remove(crate::standing::ENV_FILE)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .inspect_err(note_refusal)
            .is_ok_and(|s| s.success())
    }

    pub(crate) fn start_args(name: &str, command: &str, home: Option<String>) -> Vec<String> {
        let mut args: Vec<String> = ["new-session", "-d", "-s", name].map(String::from).to_vec();
        if let Some(home) = home.filter(|home| !home.is_empty()) {
            args.extend(["-e".to_string(), format!("PR_WATCH_DEV_HOME={home}")]);
        }
        args.push(command.to_string());
        args
    }

    fn exact(name: &str) -> String {
        format!("={name}")
    }
}

impl Tmux for RealTmux {
    fn has(&self, name: &str) -> bool {
        Self::ask(&["has-session", "-t", &Self::exact(name)])
    }
    fn check(&self, name: &str) -> Result<bool, crate::Error> {
        let panes = crate::reader::procs::panes()?;
        Ok(panes.iter().any(|(session, _)| session == name))
    }
    fn start(&self, name: &str, command: &str) {
        let args = Self::start_args(name, command, std::env::var("PR_WATCH_DEV_HOME").ok());
        Self::ask(&args.iter().map(String::as_str).collect::<Vec<_>>());
    }
    fn kill(&self, name: &str) {
        Self::ask(&["kill-session", "-t", &Self::exact(name)]);
    }
    fn list(&self) -> Vec<String> {
        self.listed().unwrap_or_default()
    }
    fn listed(&self) -> Result<Vec<String>, crate::Error> {
        let out = Command::new("tmux")
            .args(["list-sessions", "-F", "#{session_name}"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .inspect_err(note_refusal)
            .at("tmux")?;
        if !out.status.success() {
            return Ok(vec![]);
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect())
    }
}

struct SessionPids {
    child: Option<i32>,
    host: Option<i32>,
}

pub struct HostSessions {
    state: StateDir,
    direct: bool,
}

impl HostSessions {
    pub fn for_tools(tools: &Path) -> Self {
        let home = DevHome::of(tools);
        Self {
            state: StateDir::new(home.join("h")),
            direct: std::env::var_os("PRW_HOST_DIRECT").is_some_and(|v| v == "1"),
        }
    }

    pub fn direct_at(state_dir: PathBuf) -> Self {
        Self {
            state: StateDir::new(state_dir),
            direct: true,
        }
    }

    fn sessions_dir(&self) -> PathBuf {
        self.state.join("sessions")
    }

    fn meta_path(&self, name: &str) -> PathBuf {
        self.sessions_dir().join(format!("{name}.meta.json"))
    }

    fn sock_path(&self, name: &str) -> PathBuf {
        self.sessions_dir().join(format!("{name}.sock"))
    }

    pub(crate) fn sock_path_refusal(&self, name: &str) -> Option<String> {
        let sock = self.sock_path(name);
        let len = sock.as_os_str().len();
        if len > MAX_SOCK_PATH_BYTES {
            Some(format!(
                "refused: session socket path is {len} bytes (limit {MAX_SOCK_PATH_BYTES}): {}",
                sock.display()
            ))
        } else {
            None
        }
    }

    fn read_pids(&self, name: &str) -> SessionPids {
        let Ok(text) = std::fs::read_to_string(self.meta_path(name)) else {
            return SessionPids {
                child: None,
                host: None,
            };
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return SessionPids {
                child: None,
                host: None,
            };
        };
        let child = value["pid"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|p| *p > 0);
        let host = value["host_pid"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|p| *p > 0);
        SessionPids { child, host }
    }

    fn pid_alive(pid: i32) -> bool {
        pid > 0 && unsafe { libc::kill(pid, 0) == 0 }
    }

    fn build_setup() -> Setup {
        let mut unset: Vec<String> = session_env::MARKS
            .iter()
            .map(|k| (*k).to_string())
            .collect();
        unset.push(crate::standing::ENV_FILE.to_string());
        let mut setup = Setup {
            dir: None,
            env: Vec::new(),
            unset,
        };
        if let Ok(home) = std::env::var("PR_WATCH_DEV_HOME") {
            if !home.is_empty() {
                setup.env.push(("PR_WATCH_DEV_HOME".to_string(), home));
            }
        }
        setup
    }

    fn launch(&self) -> Launch<'_> {
        let launchctl: Option<Arc<dyn Launchctl>> = (cfg!(target_os = "macos") && !self.direct)
            .then(|| Arc::new(RealLaunchctl) as Arc<dyn Launchctl>);
        Launch::new(&self.state).with_launchctl(launchctl)
    }

    fn find_host_exe() -> Option<PathBuf> {
        let name = prw_core::session::start::host_exe_name();
        let mut dirs = vec![DevHome::mac().join("bin")];
        if let Ok(dir) = prw_core::session::start::bin_dir() {
            dirs.push(dir);
        }
        if let Some(tools) = std::env::var_os("PR_WATCH_TOOLS").filter(|v| !v.is_empty()) {
            if let Some(repo) = PathBuf::from(tools).parent() {
                dirs.push(repo.join("target/release"));
                dirs.push(repo.join("target/debug"));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().skip(1).take(6) {
                dirs.push(ancestor.join("target/release"));
                dirs.push(ancestor.join("target/debug"));
            }
        }
        dirs.into_iter()
            .map(|dir| dir.join(&name))
            .find(|path| path.is_file())
    }
}

impl Tmux for HostSessions {
    fn has(&self, name: &str) -> bool {
        let pids = self.read_pids(name);
        if pids.child.is_some_and(Self::pid_alive) || pids.host.is_some_and(Self::pid_alive) {
            return true;
        }
        name.parse::<SessionId>()
            .is_ok_and(|id| Client::new(&self.state).info(&id).is_ok())
    }

    fn check(&self, name: &str) -> Result<bool, crate::Error> {
        let table = crate::reader::procs::ps()?;
        let panes = crate::reader::procs::panes_from_meta(&self.sessions_dir(), &table);
        Ok(panes.iter().any(|(session, _)| session == name))
    }

    fn start(&self, name: &str, command: &str) {
        let Ok(id) = name.parse::<SessionId>() else {
            return;
        };
        if let Some(msg) = self.sock_path_refusal(name) {
            eprintln!("{msg}");
            note_refusal(&std::io::Error::new(std::io::ErrorKind::InvalidInput, msg));
            return;
        }
        self.launch().sweep_launchd_files();
        let Some(host_exe) = Self::find_host_exe() else {
            return;
        };
        let setup = Self::build_setup();
        let cmd = vec!["/bin/sh".to_string(), "-c".to_string(), command.to_string()];
        let job = Job {
            job: "dev",
            ticket: "",
            pr: "",
        };
        if let Err(
            StartError::HostNotStarted(ref io_err)
            | StartError::Io {
                why: ref io_err, ..
            },
        ) = self
            .launch()
            .with_host(host_exe)
            .start(&id, &job, &setup, &cmd)
        {
            note_refusal(io_err);
        }
    }

    fn kill(&self, name: &str) {
        let pids = self.read_pids(name);
        if let Ok(id) = name.parse::<SessionId>() {
            let _ = Client::new(&self.state).end(&id);
        }
        if let Ok(id) = name.parse::<SessionId>() {
            self.launch().leave_launchd(&id);
        }
        let sock = self.sock_path(name);
        let meta = self.meta_path(name);
        let soft_deadline = Instant::now() + Duration::from_millis(1500);
        let hard_deadline = Instant::now() + Duration::from_secs(3);
        let mut forced = false;
        while Instant::now() < hard_deadline {
            let child_alive = pids.child.is_some_and(Self::pid_alive);
            let host_alive = pids.host.is_some_and(Self::pid_alive);
            if !sock.exists() && !child_alive && !host_alive {
                break;
            }
            if !forced && Instant::now() >= soft_deadline {
                if let Some(p) = pids.child {
                    unsafe {
                        libc::kill(-p, libc::SIGKILL);
                    }
                }
                if let Some(h) = pids.host {
                    unsafe {
                        libc::kill(h, libc::SIGKILL);
                    }
                }
                forced = true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = std::fs::remove_file(&meta);
        let _ = std::fs::remove_file(&sock);
    }

    fn list(&self) -> Vec<String> {
        self.listed().unwrap_or_default()
    }

    fn listed(&self) -> Result<Vec<String>, crate::Error> {
        let table = crate::reader::procs::ps()?;
        Ok(
            crate::reader::procs::panes_from_meta(&self.sessions_dir(), &table)
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
        )
    }
}

pub(crate) fn use_tmux_val(value: Option<&str>) -> bool {
    value == Some("tmux")
}

pub fn use_tmux() -> bool {
    use_tmux_val(std::env::var("PRW_DEV_MUX").ok().as_deref())
}

pub fn attach_hint_for(name: &str, tmux: bool) -> String {
    if tmux {
        format!("tmux attach -t {name}")
    } else {
        format!("prw-dev run attach {name}")
    }
}

pub fn attach_hint(name: &str) -> String {
    attach_hint_for(name, use_tmux())
}

pub(crate) fn active_tmux_for(env_tmux: bool, host_exists: bool) -> bool {
    env_tmux || !host_exists
}

pub fn host_available() -> bool {
    HostSessions::find_host_exe().is_some()
}

pub fn active_tmux() -> bool {
    active_tmux_for(use_tmux(), host_available())
}

pub fn mux(tools: &Path) -> Box<dyn Tmux> {
    if active_tmux() {
        Box::new(RealTmux)
    } else {
        Box::new(HostSessions::for_tools(tools))
    }
}

pub fn legacy_tmux_sessions_on(state_dir: &Path, legacy: &dyn Tmux) -> Vec<String> {
    if state_dir.join(".mux-cutover-done").exists() {
        return Vec::new();
    }
    legacy
        .list()
        .into_iter()
        .filter(|session| {
            session.starts_with("pr-watch-")
                && !crate::devchat::DevChat::is_name(session)
                && session != crate::watchdog::handover::HANDOVER_SESSION
        })
        .collect()
}

pub fn drain_legacy_tmux_on(state_dir: &Path, legacy: &dyn Tmux, stamp: &str) -> Vec<String> {
    let mark = state_dir.join(".mux-cutover-done");
    if mark.exists() {
        return Vec::new();
    }
    let stopped = legacy_tmux_sessions_on(state_dir, legacy);
    for session in &stopped {
        legacy.kill(session);
    }
    let _ = std::fs::create_dir_all(state_dir);
    let _ = std::fs::write(&mark, format!("{stamp}\n"));
    stopped
}

pub fn restart_detached(tools: &Path, name: &str, command: &str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    restart_detached_with(&exe, tools, name, command);
}

pub(crate) fn restart_detached_with(exe: &Path, tools: &Path, name: &str, command: &str) {
    use std::os::unix::process::CommandExt;
    let _ = Command::new(exe)
        .args(["run", "restart-session", name, command])
        .env("PR_WATCH_TOOLS", tools)
        .env_remove(crate::standing::ENV_FILE)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .inspect_err(note_refusal);
}

#[cfg(test)]
pub(crate) fn ensure_host_built() {
    static BUILT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        let release = repo.join("target/release/pr-watch-session");
        let debug = repo.join("target/debug/pr-watch-session");
        if release.is_file() || debug.is_file() {
            return;
        }
        let status = Command::new(crate::program::Program::cargo())
            .args(["build", "-p", "prw-host", "--manifest-path"])
            .arg(repo.join("Cargo.toml"))
            .status()
            .unwrap();
        assert!(status.success(), "cargo build -p prw-host failed");
    });
}

#[cfg(test)]
pub(crate) fn short_sock_root(base: &Path, tag: &str) -> PathBuf {
    let leaf = format!("prw-{tag}-{}", std::process::id());
    let short = Path::new("/tmp").join(&leaf);
    let _ = std::fs::remove_dir_all(&short);
    if std::fs::create_dir_all(&short).is_ok() {
        return short;
    }
    let fallback = base.join(&leaf);
    let _ = std::fs::remove_dir_all(&fallback);
    std::fs::create_dir_all(&fallback).unwrap();
    fallback
}

#[cfg(test)]
#[path = "tests/tmux.rs"]
mod tests;
