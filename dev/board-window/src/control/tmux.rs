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

pub struct HostSessions {
    state: StateDir,
    host_dir: PathBuf,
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

    fn read_pids(&self, name: &str) -> (Option<i32>, Option<i32>) {
        let Ok(text) = std::fs::read_to_string(self.meta_path(name)) else {
            return (None, None);
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return (None, None);
        };
        let pid = value["pid"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|p| *p > 0);
        let host_pid = value["host_pid"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|p| *p > 0);
        (pid, host_pid)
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

    #[cfg(not(target_os = "macos"))]
    fn bootout_plist(&self, _name: &str) {}

    #[cfg(target_os = "macos")]
    fn host_exe_for_launchd() -> Option<PathBuf> {
        let name = prw_core::session::start::host_exe_name();
        let mut dirs = vec![DevHome::mac().join("bin")];
        if let Ok(dir) = prw_core::session::start::bin_dir() {
            dirs.push(dir);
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

    #[cfg(target_os = "macos")]
    fn start_via_launchd(&self, id: &SessionId, command: &str) -> bool {
        let Some(host_exe) = Self::host_exe_for_launchd() else {
            return false;
        };
        if std::fs::create_dir_all(&self.host_dir).is_err() {
            return false;
        }
        let name = id.as_str();
        let label = Self::plist_label(name);
        let plist = self.plist_path(name);
        let domain = Self::gui_domain();
        let _ = Command::new("/bin/launchctl")
            .args(["bootout", &format!("{domain}/{label}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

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
        let mut env_entries = Vec::new();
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
        let args_xml: String = args
            .iter()
            .map(|a| format!("    <string>{}</string>\n", xml_escape(a)))
            .collect();
        let env_xml: String = env_entries
            .iter()
            .map(|(k, v)| {
                format!(
                    "    <key>{}</key>\n    <string>{}</string>\n",
                    xml_escape(k),
                    xml_escape(v)
                )
            })
            .collect();
        let body = format!(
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
  <string>Background</string>\n\
  <key>RunAtLoad</key>\n\
  <true/>\n\
</dict>\n\
</plist>\n",
            xml_escape(&label)
        );
        if std::fs::write(&plist, body).is_err() {
            return false;
        }
        let ok = Command::new("/bin/launchctl")
            .args(["bootstrap", &domain])
            .arg(&plist)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .inspect_err(note_refusal)
            .is_ok_and(|s| s.success());
        if !ok {
            let _ = std::fs::remove_file(&plist);
            return false;
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if Client::new(&self.state).info(id).is_ok() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        false
    }

    #[cfg(not(target_os = "macos"))]
    fn start_via_launchd(&self, _id: &SessionId, _command: &str) -> bool {
        false
    }
}

#[cfg(target_os = "macos")]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl Tmux for HostSessions {
    fn has(&self, name: &str) -> bool {
        let (pid, host_pid) = self.read_pids(name);
        if pid.is_some_and(Self::pid_alive) || host_pid.is_some_and(Self::pid_alive) {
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
        if !self.direct && self.start_via_launchd(&id, command) {
            return;
        }
        let setup = Self::build_setup();
        let cmd = vec!["/bin/sh".to_string(), "-c".to_string(), command.to_string()];
        let job = Job {
            job: "dev",
            ticket: "",
            pr: "",
        };
        if let Err(why) = Launch::new(&self.state).start(&id, &job, &setup, &cmd) {
            match why {
                StartError::HostNotStarted(ref io_err)
                | StartError::Io {
                    why: ref io_err, ..
                } => {
                    note_refusal(io_err);
                }
                _ => {}
            }
        }
    }

    fn kill(&self, name: &str) {
        let (pid, host_pid) = self.read_pids(name);
        if let Ok(id) = name.parse::<SessionId>() {
            let _ = Client::new(&self.state).end(&id);
        }
        self.bootout_plist(name);
        let sock = self.sock_path(name);
        let meta = self.meta_path(name);
        let soft_deadline = Instant::now() + Duration::from_millis(1500);
        let hard_deadline = Instant::now() + Duration::from_secs(3);
        let mut forced = false;
        while Instant::now() < hard_deadline {
            let child_alive = pid.is_some_and(Self::pid_alive);
            let host_alive = host_pid.is_some_and(Self::pid_alive);
            if !sock.exists() && !child_alive && !host_alive {
                break;
            }
            if !forced && Instant::now() >= soft_deadline {
                if let Some(p) = pid {
                    unsafe {
                        libc::kill(-p, libc::SIGKILL);
                    }
                }
                if let Some(h) = host_pid {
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

pub fn mux(tools: &Path) -> Box<dyn Tmux> {
    Box::new(HostSessions::for_tools(tools))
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
#[path = "tests/tmux.rs"]
mod tests;
