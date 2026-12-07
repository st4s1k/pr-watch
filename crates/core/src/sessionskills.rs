use std::fs;
use std::path::Path;

use crate::release::Release;
use prw_types::paths;
use prw_types::statedir::StateDir;

pub struct SessionSkills<'a> {
    state_dir: &'a StateDir,
}

impl<'a> SessionSkills<'a> {
    pub fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub fn link(&self, release: &Path) -> std::io::Result<usize> {
        let skills_in = Release::skills_in(release);
        let mut linked = 0;
        for name in paths::SESSION_ONLY {
            let source = skills_in.join(name);
            if !source.join("SKILL.md").is_file() {
                continue;
            }
            let at = self.state_dir.session_skills().join("skills").join(name);
            if fs::symlink_metadata(&at).is_ok() {
                continue;
            }
            let copy = self.state_dir.join("skills").join(name);
            let base = self.state_dir.join("skills-base").join(name);
            if !copy.is_dir() {
                Self::copy_tree(&source, &copy)?;
                Self::copy_tree(&source, &base)?;
            }
            fs::create_dir_all(at.parent().unwrap_or(&at))?;
            Self::symlink(&copy, &at)?;
            self.write_plugin()?;
            linked += 1;
        }
        Ok(linked)
    }

    pub fn write_plugin(&self) -> std::io::Result<()> {
        let manifest = self
            .state_dir
            .session_skills()
            .join(".claude-plugin/plugin.json");
        if manifest.is_file() {
            return Ok(());
        }
        fs::create_dir_all(manifest.parent().unwrap_or(&manifest))?;
        fs::write(
            manifest,
            "{\"name\":\"prw\",\"version\":\"1.0.0\",\"description\":\"PR Watch's session-only skills\"}\n",
        )
    }

    pub fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)?.flatten() {
            let (source, target) = (entry.path(), to.join(entry.file_name()));
            if entry.file_name().to_string_lossy() == ".DS_Store" {
                continue;
            }
            if source.is_dir() {
                Self::copy_tree(&source, &target)?;
            } else {
                fs::copy(&source, &target)?;
            }
        }
        Ok(())
    }

    #[cfg(unix)]
    pub fn symlink(to: &Path, at: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(to, at)
    }

    #[cfg(windows)]
    pub fn symlink(to: &Path, at: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_dir(to, at)
    }
}
