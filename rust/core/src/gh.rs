//! The gh adapter: gh is found per system (PATH first, which also knows `.exe` and `.cmd` on Windows; then the places
//! Homebrew and the installers use), and every call has a limit: a call that goes past it is killed. Its stand-in in
//! tests is the testkit's fake gh, first on PATH.
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub use crate::process::{Failed, Reply};

/// Where gh lives when it is not on PATH.
const PLACES: [&str; 4] = [
    "/opt/homebrew/bin/gh",
    "/usr/local/bin/gh",
    "/home/linuxbrew/.linuxbrew/bin/gh",
    "C:\\Program Files\\GitHub CLI\\gh.exe",
];

pub struct Gh {
    program: PathBuf,
}

impl Gh {
    pub fn find() -> Result<Gh, String> {
        let program = which::which("gh")
            .ok()
            .or_else(|| {
                PLACES
                    .iter()
                    .map(PathBuf::from)
                    .find(|place| place.is_file())
            })
            .ok_or("gh is not installed: PR Watch reads GitHub through it")?;
        Ok(Gh { program })
    }

    /// `gh <args>` for `host` (github.com when empty), killed after `limit` (`PRW_GH_LIMIT_MS` shortens it for tests).
    pub fn call(&self, host: &str, args: &[String], limit: Duration) -> Result<Reply, Failed> {
        let limit = std::env::var("PRW_GH_LIMIT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(limit, Duration::from_millis);
        let mut command = Command::new(&self.program);
        command.args(args);
        if !host.is_empty() && host != "github.com" {
            command.args(["--hostname", host]);
        }
        command
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1");
        crate::process::run(command, "gh", limit)
    }
}
