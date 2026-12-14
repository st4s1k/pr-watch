use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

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

#[cfg(test)]
#[path = "tests/tmux.rs"]
mod tests;
