#![allow(clippy::disallowed_methods)]
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub use crate::process::Failed;
use crate::GitError;

const PLACES: [&str; 4] = [
    "/opt/homebrew/bin/git",
    "/usr/local/bin/git",
    "/home/linuxbrew/.linuxbrew/bin/git",
    "C:\\Program Files\\Git\\cmd\\git.exe",
];

const LIMIT: Duration = Duration::from_secs(300);

pub struct Git {
    program: PathBuf,
}

impl Git {
    pub fn find() -> Result<Git, GitError> {
        let program = which::which("git")
            .ok()
            .or_else(|| {
                PLACES
                    .iter()
                    .map(PathBuf::from)
                    .find(|place| place.is_file())
            })
            .ok_or(GitError::NoGit)?;
        Ok(Git { program })
    }

    pub fn run(&self, dir: &Path, args: &[&str]) -> Result<String, Failed> {
        self.run_env(dir, args, &[])
    }

    pub fn run_env(
        &self,
        dir: &Path,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<String, Failed> {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(dir)
            .envs(env.iter().copied())
            .env("GIT_TERMINAL_PROMPT", "0");
        crate::process::run(command, "git", LIMIT).map(|reply| reply.out.trim().to_string())
    }

    pub fn read(&self, dir: &Path, args: &[&str], also: &[i32]) -> Result<(i32, String), Failed> {
        let out = Command::new(&self.program)
            .args(args)
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|why| Failed::Said(format!("git cannot run: {why}")))?;
        let code = out.status.code().unwrap_or(-1);
        if code == 0 || also.contains(&code) {
            return Ok((code, String::from_utf8_lossy(&out.stdout).into_owned()));
        }
        let err = String::from_utf8_lossy(&out.stderr);
        Err(Failed::Said(
            err.lines()
                .last()
                .unwrap_or("git failed")
                .trim()
                .to_string(),
        ))
    }

    pub fn merges(&self, dir: &Path, base: &str, head: &str) -> Result<bool, GitError> {
        let out = Command::new(&self.program)
            .args(["merge-tree", "--write-tree", "--quiet", base, head])
            .current_dir(dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(GitError::GitNotRun)?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(GitError::Git(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            )),
        }
    }

    pub fn rebasing(&self, dir: &Path) -> bool {
        ["rebase-merge", "rebase-apply"].iter().any(|name| {
            self.run(dir, &["rev-parse", "--git-path", name])
                .is_ok_and(|path| dir.join(path).exists())
        })
    }

    pub fn default_branch(&self, dir: &Path) -> String {
        self.run(
            dir,
            &[
                "symbolic-ref",
                "--quiet",
                "--short",
                "refs/remotes/origin/HEAD",
            ],
        )
        .ok()
        .and_then(|name| name.strip_prefix("origin/").map(String::from))
        .unwrap_or_else(|| "main".into())
    }

    pub fn rebasing_from(&self, dir: &Path) -> Option<String> {
        ["rebase-merge/orig-head", "rebase-apply/orig-head"]
            .iter()
            .find_map(|name| {
                let path = self.run(dir, &["rev-parse", "--git-path", name]).ok()?;
                let head = std::fs::read_to_string(dir.join(path)).ok()?;
                Some(head.trim().to_string())
            })
    }
}

pub fn said(failed: Failed) -> String {
    match failed {
        Failed::TimedOut => "git took too long".into(),
        Failed::Said(words) => words,
    }
}
