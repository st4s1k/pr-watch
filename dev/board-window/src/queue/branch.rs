// Git on the queue folder: the worktree of branch `queue` made or found, every change committed, pulled and pushed (3 tries).
// Git runs with a time limit: one hung call must not hold the lock for ever. Never in a folder that is no worktree of its own:
// git would go on in the clone around it and commit its files on main.
use super::ran::Ran;
use super::BRANCH;
use crate::cmds::files;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The branch `queue` of the clone and the worktree it is checked out in
pub struct Branch {
    pub tools: PathBuf,
    pub repo: PathBuf,
    pub root: PathBuf,
    pub bin: PathBuf,
    pub timeout: Duration,
}

impl Branch {
    const TRIES: u32 = 3; // a push that lost: pulled and pushed again this many times
    const SSH_NOISE: [&'static str; 3] = ["post-quantum", "store now", "upgraded"]; // the SSH warnings git passes on

    /// One line in queue.log, as the runners write theirs
    pub fn say(&self, line: &str) {
        files::say(&self.tools, &format!("queue folder: {line}"));
    }

    fn drain(mut from: impl Read + Send + 'static) -> mpsc::Receiver<String> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = from.read_to_string(&mut text);
            let _ = tx.send(text);
        });
        rx
    }

    /// That git in `dir`, what it says printed (when `loud`) without the SSH warnings (twin of `quietGit`): whether it went well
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

    /// What <dir> has uncommitted goes on a new branch stopped/<name>-<time> made at its HEAD, its commit's message opening with
    /// <why>; the folder is left clean for the next build. None: no folder, or nothing to keep
    pub fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Option<(String, bool)> {
        if !dir.is_dir() {
            return None;
        }
        let git = |args: &[&str]| self.run(dir, args, "");
        git(&["rebase", "--abort"]); // a rebase settled halfway: its commit stays as it was
        if git(&["status", "--porcelain"]).stdout.trim().is_empty() {
            return None;
        }
        let branch = format!(
            "stopped/{name}-{}",
            jiff::Zoned::now().strftime("%Y%m%d-%H%M%S")
        );
        let message = format!("{why}: what the session left uncommitted");
        let ok = git(&["add", "-A"]).ok() // first: it settles an unmerged path as it is, markers included
            && git(&["checkout", "-q", "-b", &branch]).ok()
            && git(&["commit", "-q", "--no-verify", "-m", &message]).ok();
        git(&["checkout", "-q", "--detach"]);
        Some((branch, ok))
    }

    /// `git -C <folder> <args>` with `input` on its stdin; killed (one queue.log line) after the timeout
    pub(crate) fn run(&self, folder: &Path, args: &[&str], input: &str) -> Ran {
        self.run_env(folder, args, input, &[])
    }

    /// The same with `env` set for that call (a commit's dates)
    pub(crate) fn run_env(
        &self,
        folder: &Path,
        args: &[&str],
        input: &str,
        env: &[(&str, &str)],
    ) -> Ran {
        let child = Command::new(&self.bin)
            .arg("-C")
            .arg(folder)
            .args(args)
            .envs(env.iter().copied())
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
            Branch::drain(child.stdout.take().expect("piped")),
            Branch::drain(child.stderr.take().expect("piped")),
        );
        let began = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s.code().unwrap_or(1),
                Ok(None) if began.elapsed() > self.timeout => {
                    let _ = child.kill(); // the kill lets the lock go
                    let _ = child.wait();
                    self.say(&format!("queue git timed out: {}", args.join(" ")));
                    break 1;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break 1,
            }
        };
        let wait = Duration::from_secs(1); // a child of a killed git can hold the pipes: not waited for
        Ran {
            status,
            stdout: out.recv_timeout(wait).unwrap_or_default(),
            stderr: err.recv_timeout(wait).unwrap_or_default(),
        }
    }

    /// Whether the commit `rev` touched DECISIONS.md or decisions/ (a name git does not know says no)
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

    /// git in the queue worktree; refused when the folder is no worktree
    pub fn git(&self, args: &[&str]) -> Ran {
        if !self.root.join(".git").exists() {
            return Ran::failed(format!("{} is no git worktree", self.root.display()));
        }
        self.run(&self.root, args, "")
    }

    /// git in the clone
    fn git_repo(&self, args: &[&str]) -> Ran {
        self.run(&self.repo, args, "")
    }

    /// The `queue` branch, new and empty: one commit on the empty tree. False when git said no
    fn make_branch(&self) -> bool {
        let tree = self
            .run(
                &self.repo,
                &["hash-object", "-t", "tree", "-w", "--stdin"],
                "",
            )
            .stdout
            .trim()
            .to_string(); // the empty tree
        let made = self.git_repo(&["commit-tree", &tree, "-m", "queue: the item files"]);
        if !made.ok() {
            self.say(&format!("no new branch: {}", made.stderr.trim()));
            return false;
        }
        self.git_repo(&["branch", BRANCH, made.stdout.trim()]).ok()
    }

    /// The worktree dev/queue on branch `queue`: there, or made from origin's branch, or from a new one pushed to origin.
    /// True when the folder works
    pub fn ensure(&self) -> bool {
        if self.root.join(".git").exists() {
            return true;
        }
        self.git_repo(&["fetch", "-q", "origin", BRANCH]);
        let has = |r: &str| self.git_repo(&["rev-parse", "-q", "--verify", r]).ok();
        let (local, remote) = (
            has(&format!("refs/heads/{BRANCH}")),
            has(&format!("refs/remotes/origin/{BRANCH}")),
        );
        if !local && remote {
            self.git_repo(&["branch", "--track", BRANCH, &format!("origin/{BRANCH}")]);
        } else if !local && !self.make_branch() {
            return false;
        }
        let _ = fs::create_dir_all(self.root.parent().unwrap_or(&self.root));
        let aside = self.root.with_file_name("queue.before"); // files written by hand before the worktree was there: put back after
        if self.root.is_dir() {
            let _ = fs::rename(&self.root, &aside);
        }
        let added = self.git_repo(&[
            "worktree",
            "add",
            "-q",
            &self.root.display().to_string(),
            BRANCH,
        ]);
        if aside.is_dir() {
            if added.ok() {
                Branch::copy_dir(&aside, &self.root);
                let _ = fs::remove_dir_all(&aside);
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
            let pushed = self.git(&["push", "-q", "-u", "origin", BRANCH]);
            if !pushed.ok() {
                self.say(&format!(
                    "the new branch was not pushed (offline?): {}",
                    pushed.stderr.trim()
                ));
            }
        }
        true
    }

    /// The branch rebased on origin's and pushed: 3 tries. True when it went; false (said) when not
    pub fn pull_push(&self) -> bool {
        for _ in 0..Branch::TRIES {
            let pulled = self.git(&["pull", "-q", "--rebase", "origin", BRANCH]);
            if !pulled.ok() && !pulled.stderr.contains("couldn't find remote ref") {
                self.git(&["rebase", "--abort"]);
                self.say(&format!("pull failed: {}", pulled.stderr.trim()));
                continue;
            }
            let pushed = self.git(&["push", "-q", "origin", &format!("HEAD:{BRANCH}")]);
            if pushed.ok() {
                return true;
            }
            self.say(&format!("push failed: {}", pushed.stderr.trim()));
        }
        false
    }

    /// What is staged committed as one commit; false (said) when git said no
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

    /// Everything changed in the folder committed as one commit, then pulled and pushed. True when it is on origin. The caller holds
    /// the lock (cmds/queuedir.rs)
    pub fn save(&self, message: &str) -> bool {
        self.git(&["add", "-A"]);
        if !self.git(&["diff", "--cached", "--quiet"]).ok() && !self.commit(message) {
            return false;
        }
        self.pull_push()
    }

    /// `paths` deleted from main and committed as one commit (only those paths: whatever else is changed in the clone stays as it is),
    /// then rebased on origin's main and pushed: 3 tries. A clone that is not on main is left alone (said). True when it is on origin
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

    /// The paths of the item files (.json, .md, and an old .item) changed or new in the folder, not yet committed, under the folder
    pub fn by_hand(&self) -> Vec<String> {
        let out = self.git(&["status", "--porcelain", "-uall"]).stdout;
        out.split('\n')
            .filter(|l| [".item", ".json", ".md"].iter().any(|e| l.ends_with(e)))
            .filter_map(|l| l.get(3..))
            .map(String::from)
            .collect()
    }

    /// `from` copied into `to`, folders and all (what was written by hand where the worktree goes)
    fn copy_dir(from: &Path, to: &Path) {
        let _ = fs::create_dir_all(to);
        for entry in fs::read_dir(from).into_iter().flatten().flatten() {
            let (src, dst) = (entry.path(), to.join(entry.file_name()));
            if src.is_dir() {
                Branch::copy_dir(&src, &dst)
            } else {
                let _ = fs::copy(&src, &dst);
            }
        }
    }
}
