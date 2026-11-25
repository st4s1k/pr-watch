// The parts `work`, `state` and `memory`: the folders this Mac's runners work in.
use super::agent::LaunchAgent;
use super::exclude::Exclude;
use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::cmds::devmove::DevMove;
use crate::control::RealTmux;
use crate::githooks::GitHooks;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const FOLDERS: [&str; 14] = [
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
    "release",
    "ship",
    "test",
];

/// The work, state and memory folders, as one type
pub struct Folders;

impl Folders {
    /// Spotlight indexed the builds' and tests' files (2026-10-19: disk at 590 MB/s): the folders live in <WORK>.noindex, WORK
    /// is a link to it. A real WORK folder is moved once, while no runner builds (STOPPED, or a Mac that never ran them).
    /// False: the part stops here
    fn noindex(s: &Setup) -> bool {
        let real = PathBuf::from(format!("{}.noindex", s.work.display()));
        if s.work.is_symlink() {
            let target = fs::read_link(&s.work).unwrap_or_default();
            if target != real {
                s.say(format!(
                    "pr-watch-work: a link elsewhere ({}): left as it is",
                    target.display()
                ));
            }
            return true;
        }
        if s.work.is_dir() {
            if real.exists() {
                s.say(format!(
                    "pr-watch-work: {} is there too: left as it is, merge them by hand",
                    real.display()
                ));
                return false;
            }
            if !DevHome::of(&s.t).join("state/STOPPED").exists()
                && DevHome::of(&s.t).join("state/queue.log").exists()
            {
                s.say(
                    "pr-watch-work: moves at the next prw-dev run setup with the runners stopped",
                );
                return false;
            }
            if fs::rename(&s.work, &real).is_err() {
                s.say("pr-watch-work: the move failed");
                return false;
            }
            let _ = symlink(&real, &s.work);
            let mut folders: Vec<PathBuf> = fs::read_dir(&real)
                .map(|d| d.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            folders.sort();
            for wt in folders
                .iter()
                .filter(|p| p.is_dir() && p.join(".git").exists())
            {
                Setup::quiet(
                    Command::new("git")
                        .arg("-C")
                        .arg(&s.repo)
                        .args(["worktree", "repair"])
                        .arg(wt),
                );
            }
            s.say(format!(
                "pr-watch-work: moved to {}, with a link in its place",
                real.display()
            ));
            return true;
        }
        if fs::create_dir_all(&real).is_ok() && symlink(&real, &s.work).is_ok() {
            s.say(format!(
                "pr-watch-work: made in {}, with a link",
                real.display()
            ));
            return true;
        }
        false
    }

    /// Something is there: a file, or a folder with something in it
    fn filled(dir: &Path) -> bool {
        !dir.is_dir() || fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
    }

    pub fn work(s: &mut Setup) {
        println!("Work folders, in {}", s.work.display());
        if !Self::noindex(s) {
            return;
        }
        if Setup::git(&s.repo, &["fetch", "-q", "origin"]).is_none() {
            s.say("no fetch from origin (offline?): the folders start at the origin/main this clone has");
        }
        for name in FOLDERS {
            let dir = s.work.join(name);
            if dir.join(".git").exists() {
                s.say(format!("{name}: there"));
            } else if dir.exists() && Self::filled(&dir) {
                s.say(format!(
                    "{name}: a folder that is no worktree is in the way: left as it is"
                ));
            } else {
                let _ = fs::create_dir_all(&s.work);
                if Setup::quiet(
                    Command::new("git")
                        .arg("-C")
                        .arg(&s.repo)
                        .args(["worktree", "add", "-q", "--detach"])
                        .arg(&dir)
                        .arg("origin/main"),
                ) {
                    s.say(format!("{name}: made"));
                } else {
                    s.say(format!("{name}: not made (git worktree add failed); the runner makes it when it first needs it"));
                }
            }
        }
        if crate::queue::Queue::at(&s.t).branch.ensure() {
            s.say("the queue folder: the worktree of branch queue");
        } else {
            s.say("the queue folder: not made (git could not; see state/queue.log); the runner makes it when it first needs it");
        }
    }

    /// Whether a file is in the folder, at any depth
    fn holds_file(dir: &Path) -> bool {
        fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            if e.path().is_dir() {
                Self::holds_file(&e.path())
            } else {
                true
            }
        })
    }

    /// The old inbox folder goes when it holds only empty folders (nothing reads it any more); one with a file stays
    fn old_inbox(s: &Setup) {
        let inbox = s.t.join("inbox");
        if !inbox.is_dir() {
            return;
        }
        if Self::holds_file(&inbox) {
            s.say("inbox: holds files, left as it is");
        } else if fs::remove_dir_all(&inbox).is_ok() {
            s.say("inbox: removed (nothing reads it)");
        }
    }

    fn move_home(s: &Setup) -> bool {
        let Some(mv) = DevMove::of(&s.t) else {
            return false;
        };
        if !mv.pending() {
            return false;
        }
        if !DevMove::may_run(&s.t, &RealTmux) {
            s.say("the local files move at the next Start after a Stop, or at prw-dev run setup state then");
            return false;
        }
        match mv.run() {
            Ok(lines) => {
                lines.iter().for_each(|line| s.say(line));
                if !lines.is_empty() {
                    if let Err(e) = GitHooks::install(&s.t) {
                        s.say(format!("the git hooks did not link to the new folder: {e}"));
                        // git runs no hook till then
                    }
                    LaunchAgent::rewrite(&s.t);
                    return true;
                }
                false
            }
            Err(why) => {
                s.say(format!("the local files did not move: {why}"));
                false
            }
        }
    }

    pub fn state(s: &mut Setup) {
        let moved = Self::move_home(s);
        Exclude::waiting(&s.repo, DevMove::of(&s.t).is_some_and(|m| m.pending()));
        println!("Runner state, in {}/state", DevHome::of(&s.t).display());
        let _ = fs::create_dir_all(DevHome::of(&s.t).join("state"));
        Self::old_inbox(s);
        for name in ["gate.json", "sessions.json"] {
            let file = DevHome::of(&s.t).join("state").join(name);
            if file.exists() {
                s.say(format!("{name}: there"));
            } else {
                let _ = fs::copy(s.t.join("defaults").join(name), &file);
                s.say(format!("{name}: the default"));
            }
        }
        let stopped = DevHome::of(&s.t).join("state/STOPPED");
        if !s.ran_before && !stopped.exists() {
            let now = jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string(); // this Mac's runner never ran
            let _ = fs::write(&stopped, format!("{now} after\nended {now}\n"));
            s.say(
                "STOPPED: this Mac's runner waits for Start on the dev board (prw-dev run start)",
            );
        }
        if moved {
            LaunchAgent::kick(&s.t);
        }
    }

    pub fn memory(s: &mut Setup) {
        let key: String = s
            .repo
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let folder = Setup::home()
            .join(".claude/projects")
            .join(key)
            .join("memory");
        println!("Memory notes, {}", folder.display());
        let mine = s.t.join("memory");
        if folder.is_symlink() && fs::read_link(&folder).is_ok_and(|l| l == mine) {
            s.say(format!("-> {}", mine.display()));
        } else if folder.exists() && !folder.is_symlink() {
            s.say("a folder of its own with notes: left as it is (the cutover moves this Mac's)");
        } else {
            let _ = fs::create_dir_all(folder.parent().unwrap_or(&folder));
            let _ = fs::remove_file(&folder);
            if symlink(&mine, &folder).is_ok() {
                s.say(format!("-> {}", mine.display()));
            }
        }
    }
}
