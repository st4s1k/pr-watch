use super::agent::LaunchAgent;
use super::exclude::Exclude;
use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::cmds::devmove::DevMove;
use crate::cmds::files;
use crate::githooks::GitHooks;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) const FOLDERS: [&str; 14] = [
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

const MAX_RULE_BYTES: u64 = 4600;

pub struct Folders;

impl Folders {
    fn noindex(s: &Setup) -> bool {
        let real = PathBuf::from(format!("{}.noindex", s.work.display()));
        if s.work.is_symlink() {
            let target = fs::read_link(&s.work).unwrap_or_default();
            if target != real && target != crate::buildsdisk::BuildsDisk::here().work_root() {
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

    fn filled(dir: &Path) -> bool {
        !dir.is_dir() || fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
    }

    pub fn work(s: &mut Setup) {
        println!("Work folders, in {}", s.work.display());
        if !Self::noindex(s) {
            return;
        }
        if Setup::git_signed(&s.t, &s.repo, &["fetch", "-q", "origin"]).is_none() {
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

    fn holds_file(dir: &Path) -> bool {
        fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            if e.path().is_dir() {
                Self::holds_file(&e.path())
            } else {
                true
            }
        })
    }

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

    pub(crate) fn to_workers(state: &Path) -> Vec<String> {
        let mut moved = Vec::new();
        let sessions = state.join("sessions.json");
        let has = |lane: &Value| lane.get("builders").is_some();
        if files::object(&sessions).values().any(has) {
            let _ = files::update_record(&sessions, |all| {
                for lane in all.values_mut().filter_map(Value::as_object_mut) {
                    if let Some(count) = lane.remove("builders") {
                        lane.entry("workers").or_insert(count);
                    }
                }
            });
            moved.push("sessions.json: builders is workers".to_string());
        }
        let claims = fs::read_dir(state).into_iter().flatten().flatten();
        for from in claims.map(|e| e.path()) {
            let name = from.file_name().map(|n| n.to_string_lossy().to_string());
            let Some(rest) = name.as_deref().and_then(|n| n.strip_prefix("builders-")) else {
                continue;
            };
            let to = state.join(format!("workers-{rest}"));
            if !to.exists() && fs::rename(&from, &to).is_ok() {
                moved.push(format!("builders-{rest}: now workers-{rest}"));
            }
        }
        moved
    }

    fn move_home(s: &mut Setup) -> bool {
        let Some(mv) = DevMove::of(&s.t) else {
            return false;
        };
        if !mv.pending() {
            return false;
        }
        let m = crate::control::mux(&s.t);
        if !DevMove::may_run(&s.t, m.as_ref()) {
            s.say("the local files move at the next Start after a Stop, or at prw-dev run setup state then");
            return false;
        }
        match mv.run() {
            Ok(lines) => {
                for line in &lines {
                    s.say(line);
                }
                if !lines.is_empty() {
                    if let Err(e) = GitHooks::install(&s.t) {
                        s.say(format!("the git hooks did not link to the new folder: {e}"));
                    }
                    if let Err(why) = LaunchAgent::rewrite(&s.t) {
                        s.say_needed(format!("the start-at-login file was not written: {why}"));
                    }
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
        let state = DevHome::of(&s.t).join("state");
        for line in Self::to_workers(&state) {
            s.say(line);
        }
        let stopped = DevHome::of(&s.t).join("state/STOPPED");
        if !s.ran_before && !stopped.exists() {
            let now = jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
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
        let Some(folder) = prw_core::cli::Cli::Claude.provider().memory_folder(&s.repo) else {
            return;
        };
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

    pub fn user_rules(s: &mut Setup) {
        let home = Setup::home();
        let queue = DevHome::mac_for(&home).join("queue");
        println!("User rules, {}", home.join(".claude").display());
        for line in Self::user_rules_at(&s.t, &home, &queue) {
            s.say(line);
        }
    }

    pub(crate) fn user_rules_at(tools: &Path, home: &Path, queue: &Path) -> Vec<String> {
        let mut lines = Vec::new();
        let claude = home.join(".claude");
        let rules_target = queue.join("user-rules");
        Self::link_entry(
            "rules",
            &claude.join("rules"),
            &rules_target,
            false,
            &mut lines,
        );
        Self::link_entry(
            "CLAUDE.md",
            &claude.join("CLAUDE.md"),
            &queue.join("user-claude.md"),
            true,
            &mut lines,
        );
        Self::check_user_rules(tools, &rules_target, &mut lines);
        lines
    }

    fn link_entry(
        label: &str,
        link: &Path,
        target: &Path,
        replace_if_same: bool,
        lines: &mut Vec<String>,
    ) {
        if link.is_symlink() && fs::read_link(link).is_ok_and(|to| to == target) {
            lines.push(format!("{label}: -> {}", target.display()));
            return;
        }
        if link.symlink_metadata().is_ok() && !link.is_symlink() {
            let same = replace_if_same
                && matches!(
                    (fs::read(link), fs::read(target)),
                    (Ok(local), Ok(shared)) if local == shared
                );
            if !same {
                let why = if replace_if_same {
                    format!("differs from {}", target.display())
                } else {
                    "is a folder of its own".to_string()
                };
                lines.push(format!("{label}: {} {why}: left as it is", link.display()));
                return;
            }
            if fs::remove_file(link).is_err() {
                lines.push(format!(
                    "{label}: {} could not be replaced: left as it is",
                    link.display()
                ));
                return;
            }
        } else {
            let _ = fs::create_dir_all(link.parent().unwrap_or(link));
            let _ = fs::remove_file(link);
        }
        match symlink(target, link) {
            Ok(()) => lines.push(format!("{label}: -> {}", target.display())),
            Err(why) => lines.push(format!("{label}: not linked: {why}")),
        }
    }

    fn check_user_rules(tools: &Path, rules_dir: &Path, lines: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(rules_dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"))
            .collect();
        files.sort();
        let memory = tools.join("memory");
        for path in files {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Ok(meta) = fs::metadata(&path) {
                if meta.len() > MAX_RULE_BYTES {
                    lines.push(format!(
                        "rule {name}: {} bytes (over {MAX_RULE_BYTES})",
                        meta.len()
                    ));
                }
            }
            if let Ok(text) = fs::read_to_string(&path) {
                for note in Self::rule_sources(&text) {
                    if !memory.join(format!("{note}.md")).is_file() {
                        lines.push(format!("rule {name}: missing note dev/memory/{note}.md"));
                    }
                }
            }
        }
    }

    fn rule_sources(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("Sources:") else {
                continue;
            };
            let rest = rest.trim();
            let rest = rest.strip_prefix("dev/memory:").unwrap_or(rest);
            let mut flat = String::with_capacity(rest.len());
            let mut depth: u32 = 0;
            for ch in rest.chars() {
                match ch {
                    '(' => depth += 1,
                    ')' => depth = depth.saturating_sub(1),
                    _ if depth == 0 => flat.push(ch),
                    _ => {}
                }
            }
            for part in flat.split(',') {
                let name = part.trim().trim_end_matches(".md");
                if !name.is_empty() {
                    out.push(name.to_string());
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/folders.rs"]
mod tests;
