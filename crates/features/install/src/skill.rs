//! One skill of the state folder: its copy in `<state>/skills/<name>`, its merge base in `<state>/skills-base/<name>`,
//! and its link where Claude loads it from. A folder of your own is never replaced unless you say so (`Ask::force`).
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::statedir::StateDir;
use prw_core::{claude, clock, paths};

use crate::release::Release;
use crate::skills::Ask;
use crate::SkillsError;

/// The small skill a release offers beside a skill: it loads the shipped one.
const THIN: &str = "THIN-SKILL.example.md";

/// How `~/.claude/skills/<name>` stands.
pub(crate) enum Link {
    Missing,
    /// A link to its copy in the state folder.
    Copy,
    /// A real folder: a skill of your own.
    Folder,
    /// A link somewhere else: also yours.
    Elsewhere(PathBuf),
}

/// One skill of the state folder.
pub(crate) struct Skill<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

impl<'a> Skill<'a> {
    pub fn new(state_dir: &'a StateDir, name: &'a str) -> Skill<'a> {
        Skill { state_dir, name }
    }

    /// The error of one step of skill `name`, from the io error it met.
    pub fn error(&self, step: &str) -> impl Fn(std::io::Error) -> SkillsError {
        let (name, step) = (self.name.to_string(), step.to_string());
        move |why| SkillsError::Skill {
            name: name.clone(),
            step: step.clone(),
            why,
        }
    }

    pub fn copy_dir(&self) -> PathBuf {
        self.state_dir.join("skills").join(self.name)
    }

    pub fn base_dir(&self) -> PathBuf {
        self.state_dir.join("skills-base").join(self.name)
    }

    /// Where the link of the skill is: `~/.claude/skills/<name>`, or the plugin folder for a session-only skill.
    pub fn link_path(&self) -> Result<PathBuf, SkillsError> {
        if paths::SESSION_ONLY.contains(&self.name) {
            return Ok(self
                .state_dir
                .session_skills()
                .join("skills")
                .join(self.name));
        }
        claude::skills_folder()
            .map(|folder| folder.join(self.name))
            .ok_or(SkillsError::NoHome)
    }

    pub fn state(&self) -> Result<Link, SkillsError> {
        let target = self.link_path()?;
        let Ok(meta) = fs::symlink_metadata(&target) else {
            return Ok(Link::Missing);
        };
        if !meta.file_type().is_symlink() {
            return Ok(Link::Folder);
        }
        let to = fs::read_link(&target).map_err(|why| SkillsError::File {
            path: target.clone(),
            why,
        })?;
        Ok(if to == self.copy_dir() {
            Link::Copy
        } else {
            Link::Elsewhere(to)
        })
    }

    /// Every file under `from`, copied to `to` with its relative path.
    pub fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)?.flatten() {
            let (source, target) = (entry.path(), to.join(entry.file_name()));
            if entry.file_name().to_string_lossy() == ".DS_Store" {
                continue;
            }
            if source.is_dir() {
                Skill::copy_tree(&source, &target)?;
            } else {
                fs::copy(&source, &target)?;
            }
        }
        Ok(())
    }

    #[cfg(unix)]
    pub fn link(to: &Path, at: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(to, at)
    }

    #[cfg(windows)]
    pub fn link(to: &Path, at: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_dir(to, at)
    }

    #[cfg(unix)]
    pub fn unlink(at: &Path) -> std::io::Result<()> {
        fs::remove_file(at)
    }

    #[cfg(windows)]
    pub fn unlink(at: &Path) -> std::io::Result<()> {
        fs::remove_dir(at)
    }

    /// `~/.claude/skills/<name>`, a real folder, moved to `~/.claude/skill-backups/<name>-<time>`.
    pub fn move_aside(&self, at: &Path) -> Result<PathBuf, SkillsError> {
        let name = self.name;
        let backups = claude::folder()
            .ok_or(SkillsError::NoHome)?
            .join("skill-backups");
        let moved = backups.join(format!(
            "{name}-{}",
            clock::stamp(clock::now()).replace([':', '-', ' '], "")
        ));
        fs::create_dir_all(&backups)
            .and_then(|()| fs::rename(at, &moved))
            .map_err(self.error("the old folder is not moved"))?;
        Ok(moved)
    }

    /// The skill installed from `release`: its copy and base written, linked, and its small skill.
    pub fn install(&self, release: &Path, ask: &Ask) -> Result<String, SkillsError> {
        let name = self.name;
        let (at, now) = (self.link_path()?, self.state()?);
        if matches!(now, Link::Folder) && !ask.force {
            return Ok(format!(
                "skill {name}: {} is a real folder, left alone (use --force to replace it)",
                at.display()
            ));
        }
        let copy = self.copy_dir();
        if matches!(now, Link::Copy) && copy.is_dir() {
            return Ok(format!("skill {name}: up to date"));
        }
        if ask.dry {
            return Ok(format!(
                "skill {name}: would install a copy in {}, linked",
                copy.display()
            ));
        }
        let mut said = String::new();
        match now {
            Link::Folder => {
                let to = self.move_aside(&at)?;
                said = format!("skill {name}: old folder moved to {}; ", to.display());
            }
            Link::Elsewhere(_) => {
                Skill::unlink(&at).map_err(self.error("the link is not removed"))?;
            }
            Link::Copy | Link::Missing => {}
        }
        let source = Release::skills_in(release).join(name);
        let fail = self.error("not installed");
        if !copy.is_dir() {
            Skill::copy_tree(&source, &copy).map_err(&fail)?;
            Skill::copy_tree(&source, &self.base_dir()).map_err(&fail)?;
        }
        self.link_copy()?;
        self.write_small(release).map_err(&fail)?;
        Ok(format!("{said}skill {name} installed"))
    }

    /// Its copy linked where it is loaded from, when nothing is there yet; the plugin folder written for a
    /// session-only skill.
    pub fn link_copy(&self) -> Result<(), SkillsError> {
        let name = self.name;
        let (at, copy) = (self.link_path()?, self.copy_dir());
        let fail = self.error("not linked");
        if fs::symlink_metadata(&at).is_err() {
            fs::create_dir_all(at.parent().unwrap_or(&at))
                .and_then(|()| Skill::link(&copy, &at))
                .map_err(&fail)?;
        }
        if paths::SESSION_ONLY.contains(&name) {
            self.write_plugin().map_err(&fail)?;
        }
        Ok(())
    }

    /// The small skill of `prw-<plain>`: the release's example, a real folder `~/.claude/skills/<plain>`, written when
    /// nothing is at that name. Yours from then on: an install or an update never touches it again.
    pub fn write_small(&self, release: &Path) -> std::io::Result<()> {
        let name = self.name;
        let Some(plain) = name.strip_prefix("prw-") else {
            return Ok(());
        };
        let example = Release::skills_in(release).join(name).join(THIN);
        let Some(at) = claude::skills_folder().map(|folder| folder.join(plain)) else {
            return Ok(());
        };
        if !example.is_file() || fs::symlink_metadata(&at).is_ok() {
            return Ok(());
        }
        fs::create_dir_all(&at)?;
        fs::copy(example, at.join("SKILL.md")).map(|_| ())
    }

    /// The plugin folder's description, which Claude Code needs to load its `skills/`; written once.
    fn write_plugin(&self) -> std::io::Result<()> {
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

    /// True when the two folders hold the same files with the same bytes.
    pub fn same_tree(a: &Path, b: &Path) -> bool {
        let list = |dir: &Path| -> Option<Vec<(String, PathBuf)>> {
            let mut found: Vec<_> = fs::read_dir(dir)
                .ok()?
                .flatten()
                .map(|entry| {
                    (
                        entry.file_name().to_string_lossy().into_owned(),
                        entry.path(),
                    )
                })
                .filter(|(name, _)| name != ".DS_Store")
                .collect();
            found.sort();
            Some(found)
        };
        let (Some(left), Some(right)) = (list(a), list(b)) else {
            return false;
        };
        left.len() == right.len()
            && left.iter().zip(&right).all(|((n, x), (m, y))| {
                n == m
                    && if x.is_dir() {
                        Skill::same_tree(x, y)
                    } else {
                        fs::read(x).ok() == fs::read(y).ok()
                    }
            })
    }

    /// A retired skill taken out: its link, its copy and its base. A copy you edited, or a real folder, is moved
    /// aside.
    pub fn retire(&self, into: &str, dry: bool) -> Result<Option<String>, SkillsError> {
        let name = self.name;
        let at = self.link_path()?;
        let copy = self.copy_dir();
        let now = self.state()?;
        let ours_elsewhere =
            matches!(&now, Link::Elsewhere(to) if to.file_name().is_some_and(|f| f == name));
        if matches!(now, Link::Missing) && !copy.is_dir() {
            return Ok(None);
        }
        if matches!(now, Link::Elsewhere(_)) && !ours_elsewhere {
            return Ok(None); // a link of your own to something else
        }
        if dry {
            return Ok(Some(format!(
                "skill {name}: would be removed (moved into {into})"
            )));
        }
        let mut said = format!("skill {name}: removed (moved into {into})");
        match now {
            Link::Folder => {
                let to = self.move_aside(&at)?;
                said = format!("{said}; your folder moved to {}", to.display());
            }
            Link::Copy | Link::Elsewhere(_) => {
                Skill::unlink(&at).map_err(self.error("the link is not removed"))?;
            }
            Link::Missing => {}
        }
        if copy.is_dir() {
            let edited = !Skill::same_tree(&copy, &self.base_dir());
            if edited {
                let to = self.move_aside(&copy)?;
                said = format!("{said}; your edited copy moved to {}", to.display());
            } else {
                fs::remove_dir_all(&copy).map_err(self.error("the copy is not removed"))?;
            }
        }
        let _ = fs::remove_dir_all(self.base_dir());
        Ok(Some(said))
    }
}
