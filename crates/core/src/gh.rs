#![allow(clippy::disallowed_methods)]
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use crate::GithubError;

pub use crate::process::{Failed, Reply};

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
    pub fn find() -> Result<Gh, GithubError> {
        let program = which::which("gh")
            .ok()
            .or_else(|| {
                PLACES
                    .iter()
                    .map(PathBuf::from)
                    .find(|place| place.is_file())
            })
            .ok_or(GithubError::NoGh)?;
        Ok(Gh { program })
    }

    pub fn call(&self, host: &str, args: &[String], limit: Duration) -> Result<Reply, Failed> {
        self.call_with_input(host, args, limit, "")
    }

    pub fn call_with_input(
        &self,
        host: &str,
        args: &[String],
        limit: Duration,
        input: &str,
    ) -> Result<Reply, Failed> {
        let limit = std::env::var("PRW_GH_LIMIT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(limit, Duration::from_millis);
        crate::process::run_with_input(self.command(host, args), "gh", limit, input)
    }

    fn command(&self, host: &str, args: &[String]) -> Command {
        let mut command = Command::new(&self.program);
        command.args(args);
        if !host.is_empty() && host != "github.com" {
            if matches!(args.first().map(String::as_str), Some("api" | "auth")) {
                command.args(["--hostname", host]);
            } else {
                command.env("GH_HOST", host);
            }
        }
        command
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1");
        command
    }
}

#[cfg(test)]
#[path = "tests/gh.rs"]
mod tests;
