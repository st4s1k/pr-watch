use super::busy::Busy;
use super::disk::Disk;
use super::{TargetSweep, World, IDLE};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::say;
use crate::ship::lane::Lane;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

const RUNNER_NAMES: [&str; 19] = [
    "dev",
    "bugs",
    "testfix",
    "refactor",
    "fix",
    "bugfix",
    "testfix-fix",
    "refactor-fix",
    "park",
    "park-bugs",
    "park-testfix",
    "park-refactor",
    "release",
    "ship",
    "test",
    "train",
    "tools",
    "tools-notes",
    "queue",
];

const WORKER_BASES: [&str; 5] = ["dev", "bugs", "testfix", "refactor", "tools"];

pub struct Worktrees;

impl Worktrees {
    pub fn is_runner(name: &str) -> bool {
        if RUNNER_NAMES.contains(&name) {
            return true;
        }
        for base in WORKER_BASES {
            let Some(rest) = name.strip_prefix(base).and_then(|s| s.strip_prefix('-')) else {
                continue;
            };
            let digits = rest.strip_suffix("-fix").unwrap_or(rest);
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                return true;
            }
        }
        false
    }

    fn git(dir: &Path, args: &[&str]) -> Option<Output> {
        Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .ok()
    }

    fn git_stdout(dir: &Path, args: &[&str]) -> Option<String> {
        let out = Self::git(dir, args)?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    fn is_safe_to_prune(clone: &Path, folder: &Path) -> bool {
        let Some(sym) = Self::git(folder, &["symbolic-ref", "-q", "HEAD"]) else {
            return false;
        };
        if sym.status.success() {
            return false;
        }
        let Some(sha) = Self::git_stdout(folder, &["rev-parse", "--verify", "-q", "HEAD"])
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        let Some(status) = Self::git_stdout(folder, &["status", "--porcelain"]) else {
            return false;
        };
        if !status.is_empty() {
            return false;
        }
        let Some(branches) = Self::git_stdout(clone, &["branch", "-a", "--contains", &sha]) else {
            return false;
        };
        branches.lines().any(|line| {
            let trimmed = line.trim().trim_start_matches("* ").trim();
            !trimmed.is_empty() && !trimmed.starts_with("(HEAD detached")
        })
    }

    fn removed(tools: &Path, clone: &Path, folder: &Path, how: &[&str]) -> Option<String> {
        let named = folder.to_string_lossy();
        let args: Vec<&str> = ["worktree", "remove"]
            .into_iter()
            .chain(how.iter().copied())
            .chain([named.as_ref()])
            .collect();
        Self::git(clone, &args).filter(|out| out.status.success())?;
        let line = format!("target-sweep: pruned worktree {named}");
        say(tools, &line);
        Some(line)
    }

    pub fn drop_hand(w: &dyn World, tools: &Path, clone: &Path, folder: &Path) -> Option<String> {
        Lane::hand_pid(folder.file_name()?.to_str()?).filter(|_| folder.is_dir())?;
        if let Some(twin) = TargetSweep::twin(tools, folder, &w.builds_disk()) {
            let _ = fs::remove_dir_all(twin);
        }
        Self::removed(tools, clone, folder, &["--force"])
    }

    pub fn waits_clean(folder: &Path, commits: &[String]) -> bool {
        let Some(head) = Self::git_stdout(folder, &["rev-parse", "HEAD"]) else {
            return false;
        };
        let waits = commits.iter().any(|sha| {
            !sha.is_empty() && (head.starts_with(sha.as_str()) || sha.starts_with(&head))
        });
        waits && Self::git_stdout(folder, &["status", "--porcelain"]).is_some_and(|s| s.is_empty())
    }

    pub fn prune_at(
        w: &dyn World,
        tools: &Path,
        places: &[PathBuf],
        now: SystemTime,
        seen: &mut Option<Busy>,
    ) -> Vec<String> {
        let Some(clone) = tools.parent() else {
            return vec![];
        };
        if !clone.join(".git").exists() {
            return vec![];
        }
        let state = DevHome::of(tools).join("state");
        let mut pruned = vec![];
        let works = places
            .iter()
            .filter(|place| !place.ends_with(".claude/worktrees"));
        for folder in works.flat_map(|work| Disk::folders(work)) {
            let Some(name) = folder.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if Self::is_runner(name) || !folder.join(".git").is_file() {
                continue;
            }
            if Lane::hand_pid(name).is_some() {
                if !Busy::state_holds(&state, &folder) && !Busy::in_use(w, &folder) {
                    pruned.extend(Self::drop_hand(w, tools, clone, &folder));
                }
                continue;
            }
            let Some(newest) = Disk::newest(&folder) else {
                continue;
            };
            let idle = now.duration_since(newest).map_or(0, |d| d.as_secs());
            if idle < IDLE {
                continue;
            }
            if Busy::state_holds(&state, &folder)
                || seen.get_or_insert_with(|| Busy::of(w)).holds(&folder)
            {
                continue;
            }
            if !Self::is_safe_to_prune(clone, &folder) {
                continue;
            }
            if Busy::state_holds(&state, &folder) || Busy::in_use(w, &folder) {
                continue;
            }
            TargetSweep::drop_at(w, tools, &folder);
            pruned.extend(Self::removed(tools, clone, &folder, &[]));
        }
        pruned
    }
}
