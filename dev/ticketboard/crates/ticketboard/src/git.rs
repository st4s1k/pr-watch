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
        process::run(self.command(dir, args), "git", LIMIT).map(|out| out.trim().to_string())
    }

    pub fn read(&self, dir: &Path, args: &[&str], also: &[i32]) -> Result<(i32, String), Failed> {
        process::read(self.command(dir, args), "git", LIMIT, also)
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0");
        command
    }
}
