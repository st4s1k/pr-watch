use super::ran::Ran;
use super::BRANCH;
use crate::cmds::files;
use crate::error::Error;
use crate::github::Github;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Branch {
    pub tools: PathBuf,
    pub repo: PathBuf,
    pub root: PathBuf,
    pub bin: PathBuf,
    pub timeout: Duration,
}

impl Branch {
    const TRIES: u32 = 3;
    const SSH_NOISE: [&'static str; 3] = ["post-quantum", "store now", "upgraded"];

    pub fn say(&self, line: &str) {
        files::say(&self.tools, &format!("queue folder: {line}"));
    }

    pub(crate) fn tools_in_repo(&self) -> String {
        self.tools
            .strip_prefix(&self.repo)
            .map(|sub| sub.display().to_string())
            .ok()
            .filter(|sub| !sub.is_empty())
            .unwrap_or_else(|| ".".to_string())
    }

    fn drain(mut from: impl Read + Send + 'static) -> mpsc::Receiver<String> {
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = from.read_to_string(&mut text);
            let _ = tx.send(text);
        });
        rx
    }

    pub(crate) fn quiet(&self, dir: &Path, args: &[&str], loud: bool) -> bool {
        let ran = self.run(dir, args, "");
        if loud {
            let said = format!("{}{}", ran.stdout, ran.stderr);
            said.lines()
                .filter(|l| !l.is_empty() && !Self::SSH_NOISE.iter().any(|noise| l.contains(noise)))
                .for_each(|l| println!("{l}"));
        }
        ran.ok()
    }

    pub(crate) fn stopped_name(name: &str) -> String {
        format!(
            "stopped/{name}-{}",
            jiff::Zoned::now().strftime("%Y%m%d-%H%M%S")
        )
    }

    pub fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Result<Option<String>, Error> {
        if !dir.is_dir() {
            return Ok(None);
        }
        let git = |args: &[&str]| self.run(dir, args, "");
        git(&["rebase", "--abort"]);
        let status = git(&["status", "--porcelain"]);
        if !status.ok() {
            return Err(status.error("status"));
        }
        if status.stdout.trim().is_empty() {
            return Ok(None);
        }
        let branch = Self::stopped_name(name);
        let message = format!("{why}: what the session left uncommitted");
        let failed = [
            vec!["add", "-A"],
            vec!["checkout", "-q", "-b", &branch],
            vec!["commit", "-q", "--no-verify", "-m", &message],
        ]
        .into_iter()
        .find_map(|args| {
            let ran = git(&args);
            (!ran.ok()).then(|| ran.error(args[0]))
        });
        git(&["checkout", "-q", "--detach"]);
        match failed {
            Some(error) => Err(error),
            None => Ok(Some(branch)),
        }
    }

    pub(crate) fn run(&self, folder: &Path, args: &[&str], input: &str) -> Ran {
        self.run_env(folder, args, input, &[])
    }

    fn is_network(args: &[&str]) -> bool {
        let mut i = 0;
        while i < args.len() {
            match args[i] {
                "-c" | "-C" => i += 2,
                a if a.starts_with('-') => i += 1,
                cmd => {
                    return matches!(cmd, "fetch" | "push" | "pull" | "ls-remote" | "clone");
                }
            }
        }
        false
    }

    pub fn git_args(&self, args: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        if Self::is_network(args) && !args.iter().any(|a| a.starts_with("credential.helper=")) {
            out.extend(Github::git_credential_args(&self.tools));
        }
        out.extend(args.iter().map(|s| (*s).to_string()));
        out
    }

    pub(crate) fn run_env(
        &self,
        folder: &Path,
        args: &[&str],
        input: &str,
        env: &[(&str, &str)],
    ) -> Ran {
        let mut git = self.command(folder);
        git.envs(env.iter().copied());
        self.run_command(git, args, input)
    }

    pub(crate) fn command(&self, folder: &Path) -> Command {
        let mut git = Command::new(&self.bin);
        git.arg("-C").arg(folder).env("GIT_TERMINAL_PROMPT", "0");
        git
    }

    pub(crate) fn run_command(&self, mut git: Command, args: &[&str], input: &str) -> Ran {
        let child = git
            .args(self.git_args(args))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return Ran::failed(format!("{}: {e}", self.bin.display())),
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
        let (out, err) = (
            child.stdout.take().map(Branch::drain),
            child.stderr.take().map(Branch::drain),
        );
        let began = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s.code().unwrap_or(1)),
                Ok(None) if began.elapsed() > self.timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    self.say(&format!("queue git timed out: {}", args.join(" ")));
                    break None;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break Some(1),
            }
        };
        let wait = Duration::from_secs(1);
        let said = |from: Option<mpsc::Receiver<String>>| {
            from.and_then(|rx| rx.recv_timeout(wait).ok())
                .unwrap_or_default()
        };
        let (stdout, stderr) = (said(out), said(err));
        match status {
            Some(status) => Ran {
                status,
                stdout,
                stderr,
            },
            None => Ran::stopped(self.timeout, stdout, &stderr),
        }
    }

    pub fn touched_decisions(&self, rev: &str) -> bool {
        let ran = self.git_repo(&[
            "log",
            "-1",
            "--format=%H",
            rev,
            "--",
            "DECISIONS.md",
            "decisions/",
        ]);
        ran.ok() && !ran.stdout.trim().is_empty()
    }

    pub fn git(&self, args: &[&str]) -> Ran {
        if !self.root.join(".git").exists() {
            return Ran::failed(format!("{} is no git worktree", self.root.display()));
        }
        self.run(&self.root, args, "")
    }

    pub(crate) fn git_repo(&self, args: &[&str]) -> Ran {
        self.run(&self.repo, args, "")
    }

    fn make_branch(&self) -> bool {
        let tree = self
            .run(
                &self.repo,
                &["hash-object", "-t", "tree", "-w", "--stdin"],
                "",
            )
            .stdout
            .trim()
            .to_string();
        let made = self.git_repo(&["commit-tree", &tree, "-m", "queue: the item files"]);
        if !made.ok() {
            self.say(&format!("no new branch: {}", made.stderr.trim()));
            return false;
        }
        self.git_repo(&["branch", BRANCH, made.stdout.trim()]).ok()
    }

    pub fn queue_remote(&self) -> &'static str {
        if self.git_repo(&["remote", "get-url", BRANCH]).ok() {
            BRANCH
        } else {
            "origin"
        }
    }

    pub fn pushed_ref(&self) -> String {
        format!("{}/{BRANCH}", self.queue_remote())
    }

    pub fn ensure(&self) -> bool {
        let aside = self.root.with_file_name("queue.before");
        if self.root.join(".git").exists() {
            if aside.exists() {
                self.say(&format!(
                    "queue.before is left at {}: its items are not in the queue",
                    aside.display()
                ));
            }
            return true;
        }
        let remote_name = self.queue_remote();
        self.git_repo(&["fetch", "-q", remote_name, BRANCH]);
        let has = |r: &str| self.git_repo(&["rev-parse", "-q", "--verify", r]).ok();
        let (local, remote) = (
            has(&format!("refs/heads/{BRANCH}")),
            has(&format!("refs/remotes/{remote_name}/{BRANCH}")),
        );
        if !local && remote {
            self.git_repo(&[
                "branch",
                "--track",
                BRANCH,
                &format!("{remote_name}/{BRANCH}"),
            ]);
        } else if !local && !self.make_branch() {
            return false;
        }
        let _ = fs::create_dir_all(self.root.parent().unwrap_or(&self.root));
        let left = format!(
            "queue.before is left from an earlier set-up at {}",
            aside.display()
        );
        if aside.exists() && self.root.is_dir() {
            self.say(&format!("{left}: move it away, then run again"));
            return false;
        }
        if aside.exists() {
            self.say(&format!(
                "{left}: not used, the new worktree keeps the branch's files"
            ));
        }
        let moved = self.root.is_dir() && fs::rename(&self.root, &aside).is_ok();
        let added = self.git_repo(&[
            "worktree",
            "add",
            "-q",
            &self.root.display().to_string(),
            BRANCH,
        ]);
        if moved {
            if added.ok() {
                match Branch::copy_dir(&aside, &self.root) {
                    Ok(()) => {
                        let _ = fs::remove_dir_all(&aside);
                    }
                    Err(e) => self.say(&format!(
                        "could not copy queue.before into the queue folder ({e}): its items stay at {}",
                        aside.display()
                    )),
                }
            } else {
                let _ = fs::remove_dir_all(&self.root);
                let _ = fs::rename(&aside, &self.root);
            }
        }
        if !added.ok() {
            self.say(&format!(
                "no worktree at {}: {}",
                self.root.display(),
                added.stderr.trim()
            ));
            return false;
        }
        if !remote {
            let pushed = self.git(&["push", "-q", "-u", remote_name, BRANCH]);
            if !pushed.ok() {
                self.say(&format!(
                    "the new branch was not pushed (offline?): {}",
                    pushed.stderr.trim()
                ));
            }
        }
        true
    }

    pub fn pull_push(&self) -> bool {
        let remote_name = self.queue_remote();
        for _ in 0..Branch::TRIES {
            let pulled = self.git(&["pull", "-q", "--rebase", remote_name, BRANCH]);
            if !pulled.ok() && !pulled.stderr.contains("couldn't find remote ref") {
                self.git(&["rebase", "--abort"]);
                self.say(&format!("pull failed: {}", pulled.stderr.trim()));
                continue;
            }
            let pushed = self.git(&["push", "-q", remote_name, &format!("HEAD:{BRANCH}")]);
            if pushed.ok() {
                return true;
            }
            self.say(&format!("push failed: {}", pushed.stderr.trim()));
        }
        false
    }

    pub fn commit(&self, message: &str) -> bool {
        let made = self.git(&["commit", "-q", "-m", message]);
        if !made.ok() {
            let why = if made.stderr.trim().is_empty() {
                made.stdout.trim().to_string()
            } else {
                made.stderr.trim().to_string()
            };
            self.say(&format!("commit failed: {why}"));
        }
        made.ok()
    }

    pub fn save(&self, message: &str) -> bool {
        self.git(&["add", "-A"]);
        if !self.git(&["diff", "--cached", "--quiet"]).ok() && !self.commit(message) {
            return false;
        }
        self.pull_push()
    }

    pub fn drop_from_main(&self, paths: &[String], message: &str) -> bool {
        let on = self.git_repo(&["rev-parse", "--abbrev-ref", "HEAD"]).stdout;
        if on.trim() != "main" {
            self.say(&format!(
                "specs not deleted: the clone is on {}, not main",
                on.trim()
            ));
            return false;
        }
        let mut rm = vec!["rm", "-q", "--"];
        rm.extend(paths.iter().map(String::as_str));
        let mut commit = vec!["commit", "-q", "--no-verify", "-m", message, "--"];
        commit.extend(paths.iter().map(String::as_str));
        if !self.git_repo(&rm).ok() || !self.git_repo(&commit).ok() {
            self.say("specs not deleted: git rm or commit failed");
            return false;
        }
        for _ in 0..Branch::TRIES {
            let pulled =
                self.git_repo(&["pull", "-q", "--rebase", "--autostash", "origin", "main"]);
            if !pulled.ok() {
                self.git_repo(&["rebase", "--abort"]);
                self.say(&format!("pull of main failed: {}", pulled.stderr.trim()));
                continue;
            }
            if self.git_repo(&["push", "-q", "origin", "HEAD:main"]).ok() {
                return true;
            }
        }
        self.say("specs deleted here, not pushed to main");
        false
    }

    pub fn by_hand(&self) -> Vec<String> {
        let out = self.git(&["status", "--porcelain", "-uall"]).stdout;
        out.split('\n')
            .filter(|l| [".item", ".json", ".md"].iter().any(|e| l.ends_with(e)))
            .filter_map(|l| l.get(3..))
            .map(String::from)
            .collect()
    }

    fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        let mut first = Ok(());
        for entry in fs::read_dir(from)? {
            let copied = entry.and_then(|entry| {
                let (src, dst) = (entry.path(), to.join(entry.file_name()));
                if src.is_dir() {
                    Branch::copy_dir(&src, &dst)
                } else {
                    fs::copy(&src, &dst).map(|_| ())
                }
            });
            first = first.and(copied);
        }
        first
    }
}
