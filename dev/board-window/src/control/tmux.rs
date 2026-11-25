// The tmux sessions of the runners: the real tmux, and the trait a test swaps.
use std::process::{Command, Stdio};

/// The tmux sessions of the runners: whether one runs, one started detached, one ended
pub trait Tmux {
    fn has(&self, name: &str) -> bool;
    fn start(&self, name: &str, command: &str);
    fn kill(&self, name: &str);
    /// Every session that runs, by name
    fn list(&self) -> Vec<String>;
}

/// The real tmux, with no output
pub struct RealTmux;

impl RealTmux {
    fn ask(args: &[&str]) -> bool {
        Command::new("tmux")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// The words of `tmux new-session`: a named dev home goes into the session, as a tmux server that runs does not pass on ours
    pub(crate) fn start_args(name: &str, command: &str, home: Option<String>) -> Vec<String> {
        let mut args: Vec<String> = ["new-session", "-d", "-s", name].map(String::from).to_vec();
        if let Some(home) = home.filter(|home| !home.is_empty()) {
            args.extend(["-e".to_string(), format!("PR_WATCH_DEV_HOME={home}")]);
        }
        args.push(command.to_string());
        args
    }

    /// A session by its exact name: with no "=", tmux takes the start of a name too, and pr-watch-refactor is the start of
    /// pr-watch-refactor-2
    fn exact(name: &str) -> String {
        format!("={name}")
    }
}

impl Tmux for RealTmux {
    fn has(&self, name: &str) -> bool {
        Self::ask(&["has-session", "-t", &Self::exact(name)])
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
            .output();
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
