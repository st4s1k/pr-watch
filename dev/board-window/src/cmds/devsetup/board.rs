use super::compilers::CompilerLimit;
use super::exclude::Exclude;
use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::node::Node;
use crate::program::Program;
use crate::which::Which;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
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
            if target.exists() {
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
            } else if fs::rename(&link, target).is_ok() {
                s.say(format!("skill: {l} moved into {t}"));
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
                "skill: {l} -> {t} (a new session in the clone loads it)"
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
            .filter(|n| Path::new(n).extension().is_some_and(|e| e == "md"))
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
                        "agent: {l} -> {t} (a new session in the clone loads it)"
                    ));
                }
            }
        }
    }

    fn agy_tier(model: &str) -> &'static str {
        match model.trim() {
            "haiku" => "flash",
            _ => "pro",
        }
    }

    fn agy_agent_text(name: &str, raw: &str) -> String {
        let stem = name.strip_suffix(".md").unwrap_or(name);
        let (front, body) = if let Some(rest) = raw.strip_prefix("---\n") {
            rest.split_once("\n---\n")
                .map_or(("", raw), |(f, b)| (f, b))
        } else {
            ("", raw)
        };
        let mut agent_name = stem.to_string();
        let mut desc = String::new();
        let mut model = "pro";
        for line in front.lines() {
            if let Some(v) = line.strip_prefix("name:") {
                agent_name = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("description:") {
                desc = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("model:") {
                model = Self::agy_tier(v);
            }
        }
        format!(
            "---\nname: {agent_name}\ndescription: {desc}\nmainAgent: false\nsubagent: true\nmodel: {model}\n---\n\n{}",
            body.trim_start_matches('\n')
        )
    }

    fn agy_agents(s: &Setup) {
        let Ok(found) = fs::read_dir(s.t.join("agents")) else {
            return;
        };
        let mut names: Vec<String> = found
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| Path::new(n).extension().is_some_and(|e| e == "md"))
            .collect();
        names.sort();
        let dir = s.repo.join(".agents/agents");
        let _ = fs::create_dir_all(&dir);
        Exclude::add(&s.repo, "/.agents/agents/");
        for name in names {
            let Ok(raw) = fs::read_to_string(s.t.join("agents").join(&name)) else {
                continue;
            };
            let out = Self::agy_agent_text(&name, &raw);
            let dst = dir.join(&name);
            if fs::read_to_string(&dst).ok().as_deref() != Some(out.as_str()) {
                let _ = fs::write(&dst, out);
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
        if let Some(n) = Node::find() {
            s.say(format!(
                "node: {} ({})",
                n.display(),
                Setup::output(Command::new(&n).arg("--version")).unwrap_or_default()
            ));
        } else {
            s.say("node: none that runs .ts files (22.18 or newer)");
            s.need("brew install node");
        }
        if let Some(tsc) = Which::on_path("tsc") {
            s.say(format!(
                "tsc: {}",
                Setup::output(Command::new(tsc).arg("--version")).unwrap_or_default()
            ));
        } else {
            s.say("tsc: none (the board's type check needs it)");
            s.need("npm install -g typescript");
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
        Self::agy_agents(s);
        Exclude::add(&s.repo, "/.claude/skills/");
        let manifest = s.t.join("board-window/Cargo.toml");
        s.build_release("board", "window", "prw-dev", &manifest);
        Self::build_host(s);
        CompilerLimit::ensure(s);
    }

    pub fn install_host(repo: &Path, tools: &Path) -> Result<PathBuf, crate::Error> {
        let manifest = repo.join("Cargo.toml");
        if !manifest.is_file() {
            return Err(crate::Error::Failed(format!(
                "missing {}",
                manifest.display()
            )));
        }
        let cargo = Program::cargo();
        let out = Command::new(&cargo)
            .args(["build", "--release", "-p", "prw-host", "--manifest-path"])
            .arg(&manifest)
            .current_dir(repo)
            .output()
            .map_err(|why| crate::Error::Failed(why.to_string()))?;
        if !out.status.success() {
            return Err(crate::Error::Failed(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        let dest = DevHome::of(tools).join("bin/pr-watch-session");
        Self::put_program(&repo.join("target/release/pr-watch-session"), &dest)?;
        Ok(dest)
    }

    pub(super) fn put_program(built: &Path, dest: &Path) -> Result<(), crate::Error> {
        let fail = |why: std::io::Error| crate::Error::Failed(why.to_string());
        let dir = dest.parent().unwrap_or(dest);
        fs::create_dir_all(dir).map_err(fail)?;
        let name = dest.file_name().unwrap_or_default().to_string_lossy();
        let tmp = dir.join(format!("{name}.tmp.{}", std::process::id()));
        fs::copy(built, &tmp).map_err(fail)?;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
        fs::rename(&tmp, dest).map_err(fail)
    }

    fn build_host(s: &mut Setup) {
        if !s.repo.join("Cargo.toml").is_file() {
            return;
        }
        let cargo = Setup::home().join(".cargo/bin/cargo");
        if !Setup::executable(&cargo) {
            s.say("host: no cargo yet");
            return;
        }
        match Self::install_host(&s.repo, &s.t) {
            Ok(dest) => s.say(format!(
                "host: pr-watch-session installed at {}",
                dest.display()
            )),
            Err(why) => {
                s.say(format!("host: the build failed: {why}"));
                s.need(format!(
                    "{} build --release -p prw-host --manifest-path {}",
                    cargo.display(),
                    s.repo.join("Cargo.toml").display()
                ));
            }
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
