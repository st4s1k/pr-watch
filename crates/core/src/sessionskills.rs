use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::claude;
use crate::release::Release;
use prw_types::hostpath::HostPath;
use prw_types::paths;
use prw_types::statedir::StateDir;

pub struct SessionSkills<'a> {
    state_dir: &'a StateDir,
}

impl<'a> SessionSkills<'a> {
    pub fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub fn link(&self, release: &Path, names: &[&str]) -> std::io::Result<usize> {
        let skills_in = Release::skills_in(release);
        let mut linked = 0;
        for name in names {
            let at = self.state_dir.session_skills().join("skills").join(name);
            if Self::claude_holds(name) {
                self.unlink_if_ours(&at, Some(&skills_in));
                continue;
            }
            let source = skills_in.join(name);
            if !source.join("SKILL.md").is_file() {
                continue;
            }
            let target = if paths::SESSION_ONLY.contains(name) {
                let copy = self.state_dir.join("skills").join(name);
                let base = self.state_dir.join("skills-base").join(name);
                if !copy.is_dir() {
                    Self::copy_tree(&source, &copy)?;
                    Self::copy_tree(&source, &base)?;
                }
                copy
            } else {
                source
            };
            if Self::link_to(&at, &target) {
                continue;
            }
            if fs::symlink_metadata(&at).is_ok() && !self.unlink_if_ours(&at, Some(&skills_in)) {
                continue;
            }
            fs::create_dir_all(at.parent().unwrap_or(&at))?;
            Self::symlink(&target, &at)?;
            self.write_plugin()?;
            linked += 1;
        }
        Ok(linked)
    }

    pub fn unlink_if_ours(&self, at: &Path, skills_in: Option<&Path>) -> bool {
        let copies = self.state_dir.join("skills");
        let ours = Self::link_under(at, &copies).is_some()
            || skills_in.is_some_and(|dir| Self::link_under(at, dir).is_some())
            || (Self::is_link(at) && !at.exists());
        ours && Self::unlink(at).is_ok()
    }

    pub fn claude_holds(name: &str) -> bool {
        !paths::SESSION_ONLY.contains(&name)
            && claude::skills_folder()
                .is_some_and(|folder| fs::symlink_metadata(folder.join(name)).is_ok())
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
        let target = Self::clean_path(to);
        if is_network_path(&target) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Windows skill links need a state folder on a local disk, not a network path",
            ));
        }
        junction::create(&target, at)
    }

    #[cfg(unix)]
    pub fn unlink(at: &Path) -> std::io::Result<()> {
        fs::remove_file(at)
    }

    #[cfg(windows)]
    pub fn unlink(at: &Path) -> std::io::Result<()> {
        fs::remove_dir(at)
    }

    pub fn is_link(path: &Path) -> bool {
        let symlink = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
        #[cfg(windows)]
        {
            symlink || junction::exists(path).unwrap_or(false)
        }
        #[cfg(not(windows))]
        {
            symlink
        }
    }

    pub fn link_target(path: &Path) -> std::io::Result<Option<PathBuf>> {
        if !Self::is_link(path) {
            return Ok(None);
        }
        #[cfg(windows)]
        let raw = if junction::exists(path).unwrap_or(false) {
            junction::get_target(path)?
        } else {
            fs::read_link(path)?
        };
        #[cfg(not(windows))]
        let raw = fs::read_link(path)?;
        let full = if raw.is_absolute() {
            raw
        } else {
            path.parent().map_or(raw.clone(), |parent| parent.join(raw))
        };
        Ok(Some(Self::clean_path(&full)))
    }

    pub fn clean_path(path: &Path) -> PathBuf {
        let base = path.to_str().map_or_else(
            || path.to_path_buf(),
            |text| PathBuf::from(HostPath::strip_verbatim(text)),
        );
        let full = if base.is_absolute() {
            base
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(base)
        } else {
            base
        };
        let mut out = PathBuf::new();
        for part in full.components() {
            match part {
                Component::CurDir => {}
                Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other.as_os_str()),
            }
        }
        out
    }

    pub fn same_path(a: &Path, b: &Path) -> bool {
        Self::key(a) == Self::key(b)
    }

    pub fn link_to(at: &Path, expected: &Path) -> bool {
        Self::link_target(at)
            .ok()
            .flatten()
            .is_some_and(|to| Self::same_path(&to, expected))
    }

    pub fn link_under(at: &Path, root: &Path) -> Option<PathBuf> {
        let to = Self::link_target(at).ok().flatten()?;
        Self::key(&to).starts_with(Self::key(root)).then_some(to)
    }

    fn key(path: &Path) -> PathBuf {
        let clean = Self::clean_path(path);
        #[cfg(windows)]
        {
            PathBuf::from(clean.to_string_lossy().to_ascii_lowercase())
        }
        #[cfg(not(windows))]
        {
            clean
        }
    }
}

#[cfg(windows)]
fn is_network_path(path: &Path) -> bool {
    use std::path::Prefix;

    matches!(
        path.components().next(),
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _))
    )
}

#[cfg(test)]
#[path = "tests/sessionskills.rs"]
mod tests;
