use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::process::{self, Failed};

const PLACES: [&str; 4] = [
    "/opt/homebrew/bin/git",
    "/usr/local/bin/git",
    "/home/linuxbrew/.linuxbrew/bin/git",
    "C:\\Program Files\\Git\\cmd\\git.exe",
];

const LIMIT: Duration = Duration::from_secs(60);

pub struct Git {
    program: PathBuf,
}

impl Git {
    pub fn find() -> Option<Git> {
        process::find("git", &PLACES).map(|program| Git { program })
    }

    pub fn run(&self, dir: &Path, args: &[&str]) -> Result<String, Failed> {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0");
        process::run(command, "git", LIMIT).map(|out| out.trim().to_string())
    }

    pub fn read(&self, dir: &Path, args: &[&str], also: &[i32]) -> Result<(i32, String), Failed> {
        let out = Command::new(&self.program)
            .args(args)
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|why| Failed(format!("git cannot run: {why}")))?;
        let code = out.status.code().unwrap_or(-1);
        if code == 0 || also.contains(&code) {
            return Ok((code, String::from_utf8_lossy(&out.stdout).into_owned()));
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().last().unwrap_or("git failed").trim();
        Err(Failed(last.to_string()))
    }
}
