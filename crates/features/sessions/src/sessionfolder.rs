use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::cli::hooks::Hooks;
use prw_core::cli::Cli;
use prw_core::paths;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;

use crate::options::Options;
use crate::record::Record;
use crate::skillcheck;
use crate::Error;

const RULES_HEAD: &str = "\
Read the repo's CLAUDE.md and AGENTS.md first.

Never add a Co-Authored-By or generated-with attribution line to any commit or PR text.
";

pub struct SessionFolder {
    root: PathBuf,
}

impl SessionFolder {
    pub fn at(state_dir: &StateDir, id: &prw_core::SessionId) -> SessionFolder {
        SessionFolder {
            root: state_dir.session_agents(id),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn has(&self, skill: &str) -> bool {
        let file = self
            .root
            .join(".agents")
            .join("skills")
            .join(skill)
            .join("SKILL.md");
        skillcheck::named(&file, skill)
    }

    pub fn remove(state_dir: &StateDir, id: &str) {
        let Ok(id) = id.parse::<prw_core::SessionId>() else {
            return;
        };
        let path = state_dir.session_agents(&id);
        if path.exists() {
            let _ = fs::remove_dir_all(&path);
        }
    }

    pub fn build(
        state_dir: &StateDir,
        session: &Record,
        options: &Options,
        prw: &Path,
        guard: Option<&str>,
    ) -> Result<SessionFolder, Error> {
        let id: prw_core::SessionId = session.id.parse().map_err(|why| Error::NotMade {
            folder: state_dir.session_agents_root(),
            why: std::io::Error::other(why),
        })?;
        let folder = Self::at(state_dir, &id);
        let agents = folder.root.join(".agents");
        let skills_dir = agents.join("skills");
        if folder.root.exists() {
            let _ = fs::remove_dir_all(&folder.root);
        }
        fs::create_dir_all(&skills_dir).map_err(|why| Error::NotMade {
            folder: skills_dir.clone(),
            why,
        })?;

        let mut wanted: Vec<String> = prw_guard::spec(options.words)
            .skills
            .iter()
            .map(|skill| (*skill).to_string())
            .collect();
        if options.words.on_ticket() {
            if let Some(system) = &options.system {
                for extra in Self::ticket_skills(system) {
                    if !wanted.iter().any(|one| one == &extra) {
                        wanted.push(extra);
                    }
                }
            }
        }
        for skill in &wanted {
            if let Some(source) = Self::skill_source(state_dir, skill) {
                let target = skills_dir.join(skill);
                Self::copy_dir(&source, &target).map_err(|why| Error::NotMade {
                    folder: target,
                    why,
                })?;
            }
        }

        let mut rules = String::from(RULES_HEAD);
        if let Some(system) = &options.system {
            if let Ok(extra) = fs::read_to_string(system) {
                let trimmed = extra.trim();
                if !trimmed.is_empty() {
                    rules.push('\n');
                    rules.push_str(trimmed);
                    rules.push('\n');
                }
            }
        }
        rules.push('\n');
        rules.push_str(Cli::word_table());
        let rules_path = agents.join("AGENTS.md");
        fs::write(&rules_path, rules).map_err(|why| Error::NotMade {
            folder: rules_path,
            why,
        })?;

        let hooks = Hooks::agy_file(prw, &session.id, guard);
        let hooks_path = agents.join("hooks.json");
        fs::write(&hooks_path, hooks.to_string()).map_err(|why| Error::NotMade {
            folder: hooks_path,
            why,
        })?;
        Ok(folder)
    }

    pub fn sweep(state_dir: &StateDir, conn: &Connection) {
        let root = state_dir.session_agents_root();
        let Ok(entries) = fs::read_dir(&root) else {
            return;
        };
        let live: HashSet<String> = Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .map(|record| record.id)
            .collect();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !live.contains(&name) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }

    fn skill_source(state_dir: &StateDir, skill: &str) -> Option<PathBuf> {
        let mut candidates = Vec::new();
        if paths::SESSION_ONLY.contains(&skill) {
            candidates.push(state_dir.session_skills().join("skills").join(skill));
            candidates.push(state_dir.join("skills").join(skill));
        } else {
            candidates.push(state_dir.join("skills").join(skill));
            if let Some(claude) = Cli::claude_dir() {
                candidates.push(claude.join("skills").join(skill));
            }
        }
        candidates
            .into_iter()
            .find(|path| path.join("SKILL.md").is_file())
    }

    fn ticket_skills(system: &Path) -> Vec<String> {
        let Ok(text) = fs::read_to_string(system) else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|line| line.strip_prefix("## Skill:"))
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect()
    }

    fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let src = entry.path();
            let dst = to.join(entry.file_name());
            let meta = fs::metadata(&src)?;
            if meta.is_dir() {
                Self::copy_dir(&src, &dst)?;
            } else if meta.is_file() {
                fs::copy(&src, &dst)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/sessionfolder.rs"]
mod tests;
