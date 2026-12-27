use std::path::PathBuf;

use crate::cli::Cli;
use crate::release::Release;
use prw_types::paths;
use prw_types::statedir::StateDir;

pub struct SkillFolder;

impl SkillFolder {
    pub fn of(state_dir: &StateDir, skill: &str) -> Option<PathBuf> {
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
        candidates.extend(
            Release::folder()
                .ok()
                .map(|release| Release::skills_in(&release).join(skill)),
        );
        candidates
            .into_iter()
            .find(|path| path.join("SKILL.md").is_file())
    }

    pub fn file(state_dir: &StateDir, skill: &str, rel: &str) -> Option<PathBuf> {
        let mut paths = vec![state_dir.join("skills").join(skill).join(rel)];
        if let Some(claude) = Cli::claude_dir() {
            paths.push(claude.join("skills").join(skill).join(rel));
        }
        if let Some(folder) = Self::of(state_dir, skill) {
            paths.push(folder.join(rel));
        }
        paths.into_iter().find(|path| path.is_file())
    }
}

#[cfg(test)]
#[path = "tests/skillfolder.rs"]
mod tests;
