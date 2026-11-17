// The parts `board` (node, tsc, the skill links, the window built) and `githooks`.
use super::Setup;
use crate::node::Node;
use crate::which::Which;
use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The tools of the dev board: the skill links, the window, the git hooks
pub struct BoardTools;

impl BoardTools {
    /// $REPO/.claude/skills/<name> a link to <target>; a link already right is said so. A real folder of a skill is moved
    /// into dev/skills/ when it has none of that name, else its newer or missing files are merged there (rsync -u) and the
    /// link replaces it (the maintainer, 2026-10-27: "yes, both"); any other folder is left as it is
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
                if Setup::quiet(Command::new("rsync").args(["-au", &from, &to])) && fs::remove_dir_all(&link).is_ok() {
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
            s.say(format!("skill: {l} pointed at {}", fs::read_link(&link).unwrap_or_default().display()));
            let _ = fs::remove_file(&link);
        }
        if symlink(target, &link).is_ok() {
            s.say(format!("skill: {l} -> {t} (a new Claude Code session in the clone loads it)"));
        }
    }

    /// $REPO/.claude/agents/<name>.md a link to each dev/agents/<name>.md, the dev chat's agent types (Claude Code reads
    /// them from .claude/agents/). A link already right stays, a missing or wrong one is made; a file that is no link is
    /// left as it is and named
    fn link_agents(s: &Setup) {
        let Ok(found) = fs::read_dir(s.t.join("agents")) else { return };
        let mut names: Vec<String> = found.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".md")).collect();
        names.sort();
        let dir = s.repo.join(".claude/agents");
        let _ = fs::create_dir_all(&dir);
        Self::exclude(s, "/.claude/agents/");
        for name in names {
            let (link, target) = (dir.join(&name), s.t.join("agents").join(&name));
            let (l, t) = (link.display(), target.display());
            if link.is_symlink() && fs::read_link(&link).is_ok_and(|to| to == target) {
                s.say(format!("agent: {l} -> {t}"));
            } else if link.symlink_metadata().is_ok() && !link.is_symlink() {
                s.say(format!("agent: {l} is a file, no link: left as it is"));
            } else {
                let _ = fs::remove_file(&link); // a link that points elsewhere
                if symlink(&target, &link).is_ok() {
                    s.say(format!("agent: {l} -> {t} (a new Claude Code session in the clone loads it)"));
                }
            }
        }
    }

    /// A line in the clone's .git/info/exclude, so the links setup makes never show as untracked (added once)
    fn exclude(s: &Setup, line: &str) {
        let _ = fs::create_dir_all(s.repo.join(".git/info"));
        let exclude = s.repo.join(".git/info/exclude");
        if !fs::read_to_string(&exclude).is_ok_and(|text| text.lines().any(|l| l == line)) {
            let _ = fs::OpenOptions::new().create(true).append(true).open(&exclude).and_then(|mut f| writeln!(f, "{line}"));
        }
    }

    /// The clone's own skills: ux-check and progress first, then the other folders of dev/skills/, sorted
    fn skill_names(tools: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(tools.join("skills")).map(|d| d.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        found.sort();
        let mut names: Vec<String> = ["ux-check", "progress"].map(String::from).to_vec();
        let others: Vec<String> = found.into_iter().filter(|n| !names.contains(n)).collect();
        names.extend(others);
        names
    }

    pub fn board(s: &mut Setup) {
        println!("Dev board");
        match Node::find() {
            Some(n) => s.say(format!("node: {} ({})", n.display(), Setup::output(Command::new(&n).arg("--version")).unwrap_or_default())),
            None => {
                s.say("node: none that runs .ts files (22.18 or newer)");
                s.need("brew install node");
            }
        }
        match Which::on_path("tsc") {
            Some(tsc) => s.say(format!("tsc: {}", Setup::output(Command::new(tsc).arg("--version")).unwrap_or_default())),
            None => {
                s.say("tsc: none (the board's type check needs it)");
                s.need("npm install -g typescript");
            }
        }
        // the old plugin's links go, because /devboard is now a skill
        for old in [Setup::home().join(".claude/skills/devboard"), s.repo.join(".claude/skills/devboard")] {
            if old.is_symlink() && fs::read_link(&old).is_ok_and(|l| l == s.t.join("devboard")) {
                let _ = fs::remove_file(&old);
                s.say(format!("plugin: {} removed (/devboard is gone)", old.display()));
            }
        }
        // the clone's own skills (ux-check, progress) live in dev/skills/, in git (the maintainer, 2026-10-23: "you're the boss")
        // (a real folder of ux-check or progress in the clone moves there first, when dev/skills has none of its name)
        for name in Self::skill_names(&s.t) {
            if s.t.join("skills").join(&name).is_dir() || s.repo.join(".claude/skills").join(&name).is_dir() {
                Self::link_skill(s, &name, &s.t.join("skills").join(&name));
            }
        }
        Self::link_agents(s);
        Self::exclude(s, "/.claude/skills/");
        // the board's window, the Rust program the Devboard app opens (board-window/, never shipped): built here, so it starts at once
        let cargo: PathBuf = Setup::home().join(".cargo/bin/cargo");
        let manifest = s.t.join("board-window/Cargo.toml");
        if !Setup::executable(&cargo) {
            s.say("window: no cargo yet");
            s.need("prw-dev run setup rust, then prw-dev run setup board");
        } else if Setup::quiet(Command::new(&cargo).args(["build", "--release", "--manifest-path"]).arg(&manifest)) {
            s.say("window: prw-dev built");
        } else {
            s.say("window: the build failed");
            s.need(format!("{} build --release --manifest-path {}", cargo.display(), manifest.display()));
        }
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
