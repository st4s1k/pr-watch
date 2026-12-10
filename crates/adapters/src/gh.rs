use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use prw_core::HostError;

use prw_core::process::{Failed, Reply};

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
    pub fn find() -> Result<Gh, HostError> {
        let program = which::which("gh")
            .ok()
            .or_else(|| {
                PLACES
                    .iter()
                    .map(PathBuf::from)
                    .find(|place| place.is_file())
            })
            .ok_or(HostError::NoProgram)?;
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
        let what = Self::what(args);
        let span = tracing::info_span!(target: "spans", "github.call", what = what.as_str(), ok = tracing::field::Empty)
            .entered();
        let result =
            prw_core::process::run_with_input(self.command(host, args), "gh", limit, input);
        span.record("ok", result.is_ok());
        result
    }

    fn what(args: &[String]) -> String {
        let word = |at: usize| {
            args.get(at)
                .map(String::as_str)
                .filter(|arg| !arg.starts_with('-'))
        };
        match (word(0), word(1)) {
            (Some("api"), path) => format!("api {}", Self::endpoint(path.unwrap_or_default())),
            (Some(first), Some(second)) => format!("{first} {second}"),
            (Some(first), None) => first.to_string(),
            (None, _) => String::new(),
        }
    }

    pub(crate) fn endpoint(path: &str) -> &str {
        let path = path.split('?').next().unwrap_or_default().trim_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        let first = parts.first().copied().unwrap_or_default();
        let owned = match first {
            "repos" => 2,
            "orgs" | "users" => 1,
            _ => 0,
        };
        parts
            .iter()
            .skip(1 + owned)
            .rev()
            .find(|part| !part.bytes().all(|byte| byte.is_ascii_digit()))
            .copied()
            .unwrap_or(first)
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
