use super::exclude::Exclude;
use super::Setup;
use crate::node::Node;
use crate::which::Which;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

pub struct BoardTools;

impl BoardTools {
    fn link_skill(s: &Setup, name: &str, target: &Path) {
        let link = s.repo.join(".claude/skills").join(name);
        let (l, t) = (link.display(), target.display());
        if link.is_symlink() && fs::read_link(&link).is_ok_and(|to| to == target) {
            s.say(format!("skill: {l} -> {t}"));
            return;
        }
        if link.exists() && !link.is_symlink() {
            if !target.exists() {
                if fs::rename(&link, target).is_ok() {
                    s.say(format!("skill: {l} moved into {t}"));
                }
            } else {
                let (from, to) = (format!("{l}/"), format!("{t}/"));
                if Setup::quiet(Command::new("rsync").args(["-au", &from, &to]))
                    && fs::remove_dir_all(&link).is_ok()
                {
                    s.say(format!("skill: {l} merged into {t}"));
                }
                if link.symlink_metadata().is_ok() {
                    s.say(format!("skill: {l} not merged: left as it is"));
                    return;
                }
            }
        }
        let _ = fs::create_dir_all(link.parent().unwrap_or(&link));
        if link.is_symlink() {
            s.say(format!(
                "skill: {l} pointed at {}",
                fs::read_link(&link).unwrap_or_default().display()
            ));
            let _ = fs::remove_file(&link);
        }
        if symlink(target, &link).is_ok() {
            s.say(format!(
                "skill: {l} -> {t} (a new Claude Code session in the clone loads it)"
            ));
        }
    }

    fn link_agents(s: &Setup) {
        let Ok(found) = fs::read_dir(s.t.join("agents")) else {
            return;
        };
        let mut names: Vec<String> = found
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".md"))
            .collect();
        names.sort();
        let dir = s.repo.join(".claude/agents");
        let _ = fs::create_dir_all(&dir);
        Exclude::add(&s.repo, "/.claude/agents/");
        for name in names {
            let (link, target) = (dir.join(&name), s.t.join("agents").join(&name));
            let (l, t) = (link.display(), target.display());
            if link.is_symlink() && fs::read_link(&link).is_ok_and(|to| to == target) {
                s.say(format!("agent: {l} -> {t}"));
            } else if link.symlink_metadata().is_ok() && !link.is_symlink() {
                s.say(format!("agent: {l} is a file, no link: left as it is"));
            } else {
                let _ = fs::remove_file(&link);
                if symlink(&target, &link).is_ok() {
                    s.say(format!(
                        "agent: {l} -> {t} (a new Claude Code session in the clone loads it)"
                    ));
                }
            }
        }
    }

    fn skill_names(tools: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(tools.join("skills"))
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        let mut names: Vec<String> = ["ux-check", "progress"].map(String::from).to_vec();
        let others: Vec<String> = found.into_iter().filter(|n| !names.contains(n)).collect();
        names.extend(others);
        names
    }

    pub fn board(s: &mut Setup) {
        println!("Dev board");
        match Node::find() {
            Some(n) => s.say(format!(
                "node: {} ({})",
                n.display(),
                Setup::output(Command::new(&n).arg("--version")).unwrap_or_default()
            )),
            None => {
                s.say("node: none that runs .ts files (22.18 or newer)");
                s.need("brew install node");
            }
        }
        match Which::on_path("tsc") {
            Some(tsc) => s.say(format!(
                "tsc: {}",
                Setup::output(Command::new(tsc).arg("--version")).unwrap_or_default()
            )),
            None => {
                s.say("tsc: none (the board's type check needs it)");
                s.need("npm install -g typescript");
            }
        }
        for old in [
            Setup::home().join(".claude/skills/devboard"),
            s.repo.join(".claude/skills/devboard"),
        ] {
            if old.is_symlink() && fs::read_link(&old).is_ok_and(|l| l == s.t.join("devboard")) {
                let _ = fs::remove_file(&old);
                s.say(format!(
                    "plugin: {} removed (/devboard is gone)",
                    old.display()
                ));
            }
        }
        for name in Self::skill_names(&s.t) {
            if s.t.join("skills").join(&name).is_dir()
                || s.repo.join(".claude/skills").join(&name).is_dir()
            {
                Self::link_skill(s, &name, &s.t.join("skills").join(&name));
            }
        }
        Self::link_agents(s);
        Exclude::add(&s.repo, "/.claude/skills/");
        let manifest = s.t.join("board-window/Cargo.toml");
        s.build_release("board", "window", "prw-dev", &manifest);
    }

    pub fn githooks(s: &mut Setup) {
        println!("Git hooks, core.hooksPath");
        match crate::githooks::GitHooks::install(&s.t) {
            Ok(said) => s.say(said),
            Err(said) => {
                s.say(said.to_string());
                s.need("prw-dev run setup board, then prw-dev run setup githooks");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/board.rs"]
mod tests;
