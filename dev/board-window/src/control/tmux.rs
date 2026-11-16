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
        Command::new("tmux").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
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
        Self::ask(&["new-session", "-d", "-s", name, command]);
    }
    fn kill(&self, name: &str) {
        Self::ask(&["kill-session", "-t", &Self::exact(name)]);
    }
    fn list(&self) -> Vec<String> {
        let out = Command::new("tmux").args(["list-sessions", "-F", "#{session_name}"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()).unwrap_or_default()
    }
}
