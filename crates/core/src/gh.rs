//! The gh adapter: gh is found per system (PATH first, which also knows `.exe` and `.cmd` on Windows; then the places
//! Homebrew and the installers use), and every call has a limit: a call that goes past it is killed. Its stand-in in
//! tests is the testkit's fake gh, first on PATH.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub use crate::process::{says_network, Failed, Reply};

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
        self.call_with_input(host, args, limit, "")
    }

    /// `call`, with `input` on stdin (for `--input -`: a JSON body, which `-f` fields cannot build for arrays).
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

    /// The command for `host`. Only `gh api` and `gh auth` take `--hostname`; every other command (`release download`
    /// says "unknown flag") is told the host by `GH_HOST`.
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
mod tests {
    use super::Gh;
    use std::ffi::OsStr;

    fn said(host: &str, args: &[&str]) -> (Vec<String>, Option<String>) {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let command = Gh {
            program: "gh".into(),
        }
        .command(host, &args);
        let host_env = command
            .get_envs()
            .find(|(name, _)| *name == OsStr::new("GH_HOST"))
            .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()));
        let args = command.get_args().map(|a| a.to_string_lossy().into_owned());
        (args.collect(), host_env)
    }

    #[test]
    fn a_release_download_names_the_host_by_environment_not_by_flag() {
        let (args, host_env) = said("git.example.com", &["release", "download", "v1"]);
        assert!(!args.iter().any(|arg| arg == "--hostname"));
        assert_eq!(host_env.as_deref(), Some("git.example.com"));
    }

    #[test]
    fn api_and_auth_take_the_hostname_flag() {
        let (args, host_env) = said("git.example.com", &["api", "user"]);
        assert_eq!(args, ["api", "user", "--hostname", "git.example.com"]);
        assert_eq!(host_env, None);
    }

    #[test]
    fn github_com_adds_nothing() {
        let (args, host_env) = said("github.com", &["release", "download"]);
        assert_eq!(args, ["release", "download"]);
        assert_eq!(host_env, None);
    }
}
