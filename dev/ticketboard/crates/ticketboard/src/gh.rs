use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use crate::process::{self, Failed};

const PLACES: [&str; 4] = [
    "/opt/homebrew/bin/gh",
    "/usr/local/bin/gh",
    "/home/linuxbrew/.linuxbrew/bin/gh",
    "C:\\Program Files\\GitHub CLI\\gh.exe",
];

pub struct Github {
    program: PathBuf,
}

impl Github {
    pub fn find() -> Option<Github> {
        process::find("gh", &PLACES).map(|program| Github { program })
    }

    pub fn read_within(
        &self,
        host: &str,
        args: &[String],
        limit: Duration,
    ) -> Result<String, Failed> {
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
        process::run(command, "gh", limit)
    }
}

pub fn place(url: &str) -> Option<(String, String)> {
    let (authority, path) = match url.split_once("://") {
        Some((_, after)) => after.split_once('/')?,
        None => url
            .split_once(':')
            .filter(|(_, path)| !path.starts_with('/'))?,
    };
    let host = authority.rsplit('@').next()?.split(':').next()?;
    let repo = path.trim_matches('/').trim_end_matches(".git");
    (!host.is_empty() && repo.matches('/').count() == 1)
        .then(|| (host.to_string(), repo.to_string()))
}
