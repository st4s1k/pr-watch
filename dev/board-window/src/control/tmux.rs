use crate::cmds::devhome::DevHome;
use prw_adapters::session::client::Client;
use prw_adapters::session::launch::Launch;
use prw_core::session::env as session_env;
use prw_core::session::start::{Job, Setup};
use prw_core::session::StartError;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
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
}

pub struct RealTmux;

impl RealTmux {
    pub fn take_refused() -> bool {
        REFUSED.swap(false, Ordering::Relaxed)
    }

    fn ask(args: &[&str]) -> bool {
        Command::new("tmux")
            .args(args)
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
        let out = Command::new("tmux")
            .args(["list-sessions", "-F", "#{session_name}"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .inspect_err(note_refusal);
        out.ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }
}

struct SessionPids {
    child: Option<i32>,
    host: Option<i32>,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Debug, PartialEq, Eq)]
enum LaunchdOutcome {
    Started,
    Unavailable,
    TimedOut,
}

pub struct HostSessions {
    state: StateDir,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    host_dir: PathBuf,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    direct: bool,
}

impl HostSessions {
    pub fn for_tools(tools: &Path) -> Self {
        let home = DevHome::of(tools);
        Self {
            state: StateDir::new(home.join("h")),
            host_dir: home.join("host"),
            direct: std::env::var_os("PRW_HOST_DIRECT").is_some_and(|v| v == "1"),
        }
    }

    pub fn direct_at(state_dir: PathBuf, host_dir: PathBuf) -> Self {
        Self {
            state: StateDir::new(state_dir),
            host_dir,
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
        let mut setup = Setup {
            dir: None,
            env: Vec::new(),
            unset: session_env::MARKS
                .iter()
                .map(|k| (*k).to_string())
                .collect(),
        };
        if let Ok(home) = std::env::var("PR_WATCH_DEV_HOME") {
            if !home.is_empty() {
                setup.env.push(("PR_WATCH_DEV_HOME".to_string(), home));
            }
        }
        setup
    }

    #[cfg(target_os = "macos")]
    fn plist_path(&self, name: &str) -> PathBuf {
        self.host_dir.join(format!("{name}.plist"))
    }

    #[cfg(target_os = "macos")]
    fn plist_label(name: &str) -> String {
        format!("local.pr-watch-host.{name}")
    }

    #[cfg(target_os = "macos")]
    fn gui_domain() -> String {
        format!("gui/{}", unsafe { libc::getuid() })
    }

    #[cfg(target_os = "macos")]
    fn bootout_plist(&self, name: &str) {
        let plist = self.plist_path(name);
        if !plist.exists() {
            return;
        }
        let target = format!("{}/{}", Self::gui_domain(), Self::plist_label(name));
        let _ = Command::new("/bin/launchctl")
            .args(["bootout", &target])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = std::fs::remove_file(&plist);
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

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn launchd_env_entries() -> Vec<(&'static str, String)> {
        let mut env_entries: Vec<(&'static str, String)> = session_env::QUIET
            .iter()
            .map(|(k, v)| (*k, (*v).to_string()))
            .collect();
        for key in [
            "PATH",
            "HOME",
            "USER",
            "PR_WATCH_DEV_HOME",
            "PR_WATCH_TOOLS",
        ] {
            if let Ok(val) = std::env::var(key) {
                if !val.is_empty() {
                    env_entries.push((key, val));
                }
            }
        }
        env_entries
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn build_launchd_plist(
        label: &str,
        args: &[String],
        env_entries: &[(&str, String)],
    ) -> String {
        let mut args_xml = String::new();
        for a in args {
            let _ = std::fmt::Write::write_fmt(
                &mut args_xml,
                format_args!("    <string>{}</string>\n", xml_escape(a)),
            );
        }
        let mut env_xml = String::new();
        for (k, v) in env_entries {
            let _ = std::fmt::Write::write_fmt(
                &mut env_xml,
                format_args!(
                    "    <key>{}</key>\n    <string>{}</string>\n",
                    xml_escape(k),
                    xml_escape(v)
                ),
            );
        }
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key>\n\
  <string>{}</string>\n\
  <key>ProgramArguments</key>\n\
  <array>\n\
{args_xml}\
  </array>\n\
  <key>EnvironmentVariables</key>\n\
  <dict>\n\
{env_xml}\
  </dict>\n\
  <key>ProcessType</key>\n\
  <string>Interactive</string>\n\
  <key>RunAtLoad</key>\n\
  <true/>\n\
</dict>\n\
</plist>\n",
            xml_escape(label)
        )
    }

    #[cfg(any(target_os = "macos", test))]
    fn run_launchd_lifecycle(
        plist: &Path,
        body: &str,
        timeout: Duration,
        mut pre_bootout: impl FnMut(),
        mut bootstrap: impl FnMut(&Path) -> bool,
        mut is_ready: impl FnMut() -> bool,
        mut bootout: impl FnMut(),
    ) -> LaunchdOutcome {
        if is_ready() {
            return LaunchdOutcome::Started;
        }
        pre_bootout();
        if let Some(parent) = plist.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return LaunchdOutcome::Unavailable;
            }
        }
        if std::fs::write(plist, body).is_err() {
            return LaunchdOutcome::Unavailable;
        }
        if !bootstrap(plist) {
            let _ = std::fs::remove_file(plist);
            return LaunchdOutcome::Unavailable;
        }
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if is_ready() {
                return LaunchdOutcome::Started;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        bootout();
        let _ = std::fs::remove_file(plist);
        LaunchdOutcome::TimedOut
    }

    #[cfg(target_os = "macos")]
    fn start_via_launchd(&self, id: &SessionId, command: &str) -> LaunchdOutcome {
        if Client::new(&self.state).info(id).is_ok() {
            return LaunchdOutcome::Started;
        }
        let Some(host_exe) = Self::find_host_exe() else {
            return LaunchdOutcome::Unavailable;
        };
        let name = id.as_str();
        let label = Self::plist_label(name);
        let plist = self.plist_path(name);
        let domain = Self::gui_domain();
        let target = format!("{domain}/{label}");
        let bootout_cmd = || {
            let _ = Command::new("/bin/launchctl")
                .args(["bootout", &target])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        };

        let args = [
            host_exe.display().to_string(),
            name.to_string(),
            "--state-dir".to_string(),
            self.state.display().to_string(),
            "--job".to_string(),
            "dev".to_string(),
            "--ticket".to_string(),
            String::new(),
            "--pr".to_string(),
            String::new(),
            "--".to_string(),
            "/bin/sh".to_string(),
            "-c".to_string(),
            command.to_string(),
        ];
        let env_entries = Self::launchd_env_entries();
        let body = Self::build_launchd_plist(&label, &args, &env_entries);
        Self::run_launchd_lifecycle(
            &plist,
            &body,
            Duration::from_secs(10),
            bootout_cmd,
            |path| {
                Command::new("/bin/launchctl")
                    .args(["bootstrap", &domain])
                    .arg(path)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .inspect_err(note_refusal)
                    .is_ok_and(|s| s.success())
            },
            || Client::new(&self.state).info(id).is_ok(),
            bootout_cmd,
        )
    }
}

#[cfg(any(target_os = "macos", test))]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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
        #[cfg(target_os = "macos")]
        if !self.direct {
            match self.start_via_launchd(&id, command) {
                LaunchdOutcome::Started | LaunchdOutcome::TimedOut => return,
                LaunchdOutcome::Unavailable => {}
            }
        }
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
        ) = Launch::new(&self.state)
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
        #[cfg(target_os = "macos")]
        self.bootout_plist(name);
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
        crate::reader::procs::ps()
            .map(|table| {
                crate::reader::procs::panes_from_meta(&self.sessions_dir(), &table)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect()
            })
            .unwrap_or_default()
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
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .inspect_err(note_refusal);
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
