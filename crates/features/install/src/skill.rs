use std::fs;
use std::path::{Path, PathBuf};

use prw_core::claude;
use prw_core::sessionskills::SessionSkills;
use prw_types::statedir::StateDir;
use prw_types::{clock, paths};

use crate::release::Release;
use crate::skills::Ask;
use crate::SkillsError;

const THIN: &str = "THIN-SKILL.example.md";

pub(crate) enum Link {
    Missing,
    Copy,
    Folder,
    Elsewhere(PathBuf),
}

pub(crate) struct Skill<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

impl<'a> Skill<'a> {
    pub fn new(state_dir: &'a StateDir, name: &'a str) -> Skill<'a> {
        Skill { state_dir, name }
    }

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
        if fs::symlink_metadata(&target).is_err() {
            return Ok(Link::Missing);
        }
        let Some(to) = SessionSkills::link_target(&target).map_err(|why| SkillsError::File {
            path: target.clone(),
            why,
        })?
        else {
            return Ok(Link::Folder);
        };
        Ok(if SessionSkills::same_path(&to, &self.copy_dir()) {
            Link::Copy
        } else {
            Link::Elsewhere(to)
        })
    }

    pub fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
        SessionSkills::copy_tree(from, to)
    }

    pub fn link(to: &Path, at: &Path) -> std::io::Result<()> {
        SessionSkills::symlink(to, at)
    }

    pub fn unlink(at: &Path) -> std::io::Result<()> {
        SessionSkills::unlink(at)
    }

    pub fn move_aside(&self, at: &Path) -> Result<PathBuf, SkillsError> {
        let name = self.name;
        let backups = claude::folder()
            .ok_or(SkillsError::NoHome)?
            .join("skill-backups");
        let moved = backups.join(format!("{name}-{}", clock::file_stamp(clock::now())));
        fs::create_dir_all(&backups)
            .and_then(|()| fs::rename(at, &moved))
            .map_err(self.error("the old folder is not moved"))?;
        Ok(moved)
    }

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
        if !paths::SESSION_ONLY.contains(&name) {
            let plugin_at = self.state_dir.session_skills().join("skills").join(name);
            SessionSkills::new(self.state_dir)
                .unlink_if_ours(&plugin_at, Some(&Release::skills_in(release)));
        }
        self.write_small(release).map_err(&fail)?;
        Ok(format!("{said}skill {name} installed"))
    }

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

    fn write_plugin(&self) -> std::io::Result<()> {
        SessionSkills::new(self.state_dir).write_plugin()
    }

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
            return Ok(None);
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
