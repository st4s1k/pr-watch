use std::fs;
use std::path::Path;

use prw_core::claude;
use prw_core::sessionskills::SessionSkills;
use prw_types::paths;
use prw_types::statedir::StateDir;

use crate::release::Release;
use crate::skill::{Link, Skill};
use crate::SkillsError;

const PREFIXED: [&str; 11] = [
    "check-reference",
    "diagnose",
    "jira-ticket",
    "pr-check",
    "pr-conflict",
    "pr-fix",
    "pr-implement",
    "pr-review",
    "tests",
    "write-ticket",
    "writing-std",
];
pub const OPTIONAL: [&str; 1] = ["prw-ticket-workflow"];

const RETIRED: [(&str, &str); 1] = [("simple-message", "prw-writing-std")];

pub const RENAMED: [(&str, &str); 1] = [("ticket-workflow", "prw-ticket-workflow")];

pub struct Ask<'a> {
    pub force: bool,
    pub dry: bool,
    pub review: bool,
    pub extras: &'a [&'a str],
}

#[derive(Clone, Copy, PartialEq)]
pub enum Which {
    All,
    Review,
    Optional,
}

impl Which {
    fn takes(self, name: &str) -> bool {
        match self {
            Which::All => true,
            Which::Review => !OPTIONAL.contains(&name),
            Which::Optional => OPTIONAL.contains(&name),
        }
    }
}

pub struct Skills<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Skills<'a> {
    pub fn new(state_dir: &'a StateDir) -> Skills<'a> {
        Skills { state_dir }
    }

    pub fn names(release: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(Release::skills_in(release))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().join("SKILL.md").is_file())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        found.sort();
        found
    }

    pub fn retire(&self, dry: bool) -> Result<Vec<String>, SkillsError> {
        let mut lines = Vec::new();
        for (name, into) in RETIRED {
            lines.extend(Skill::new(self.state_dir, name).retire(into, dry)?);
        }
        lines.extend(self.unlink_session_only(dry));
        lines.extend(self.retire_prefixed(dry)?);
        Ok(lines)
    }

    fn retire_prefixed(&self, dry: bool) -> Result<Vec<String>, SkillsError> {
        let copies = self.state_dir.join("skills");
        let folder = claude::skills_folder();
        let mut lines = Vec::new();
        for plain in PREFIXED {
            let current = format!("prw-{plain}");
            let was = Skill::new(self.state_dir, plain);
            let (old, new) = (
                was.copy_dir(),
                Skill::new(self.state_dir, &current).copy_dir(),
            );
            if let Some(folder) = &folder {
                let at = folder.join(plain);
                let duplicate = fs::read_link(&at).is_ok_and(|to| to.starts_with(&copies))
                    && fs::symlink_metadata(folder.join(&current)).is_ok();
                if duplicate {
                    if !dry {
                        Skill::unlink(&at)
                            .map_err(was.error("the duplicate link is not removed"))?;
                    }
                    lines.push(format!(
                        "skill {plain}: duplicate link removed (use {current})"
                    ));
                }
            }
            if !new.is_dir() {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&old) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                if !dry {
                    Skill::unlink(&old).map_err(was.error("the forwarding link is not removed"))?;
                }
                lines.push(format!("skill {plain}: forwarding link removed"));
            } else if meta.is_dir() {
                if !dry {
                    was.move_aside(&old)?;
                }
                lines.push(format!("skill {plain}: stale copy moved aside"));
            }
        }
        Ok(lines)
    }

    fn unlink_session_only(&self, dry: bool) -> Vec<String> {
        let copies = self.state_dir.join("skills");
        let mut found: Vec<(String, std::path::PathBuf)> = Vec::new();
        if let Some(folder) = claude::skills_folder() {
            for name in paths::SESSION_ONLY {
                let at = folder.join(name);
                if fs::read_link(&at).ok().as_deref() == Some(copies.join(name).as_path()) {
                    found.push((
                        format!("skill {name}: link removed (a session-only skill)"),
                        at,
                    ));
                }
            }
        }
        let plugin = self.state_dir.session_skills().join("skills");
        for entry in fs::read_dir(&plugin).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let ours = fs::read_link(entry.path()).is_ok_and(|to| to.starts_with(&copies));
            if ours && !paths::SESSION_ONLY.iter().any(|only| *only == name) {
                found.push((
                    format!("skill {name}: plugin link removed (not a session-only skill)"),
                    entry.path(),
                ));
            }
        }
        found.sort();
        found
            .into_iter()
            .filter(|(_, at)| dry || Skill::unlink(at).is_ok())
            .map(|(line, _)| line)
            .collect()
    }

    pub fn carry_prefixed(
        &self,
        release: &Path,
        shipped: &[String],
    ) -> Result<Vec<String>, SkillsError> {
        let state_dir = self.state_dir;
        let has = |name: &str| shipped.iter().any(|one| one == name);
        let mut lines = Vec::new();
        for plain in PREFIXED {
            let name = format!("prw-{plain}");
            let (was, now) = (Skill::new(state_dir, plain), Skill::new(state_dir, &name));
            let (old, new) = (was.copy_dir(), now.copy_dir());
            if !has(&name) || has(plain) || !old.is_dir() || new.exists() {
                continue;
            }
            let fail = was.error(&format!("not moved to {name}"));
            fs::rename(&old, &new).map_err(&fail)?;
            let (was_base, now_base) = (was.base_dir(), now.base_dir());
            if was_base.is_dir() && !now_base.exists() {
                fs::rename(&was_base, &now_base).map_err(&fail)?;
            }
            let earlier = claude::skills_folder()
                .map(|folder| folder.join(plain))
                .into_iter()
                .chain([state_dir.session_skills().join("skills").join(plain)]);
            let mut unlinked = false;
            for at in earlier {
                if fs::read_link(&at).ok().as_deref() == Some(old.as_path()) {
                    Skill::unlink(&at).map_err(&fail)?;
                    unlinked = true;
                }
            }
            let yours = claude::skills_folder()
                .is_some_and(|folder| fs::symlink_metadata(folder.join(plain)).is_ok());
            if unlinked || yours {
                now.link_copy()?;
                now.write_small(release).map_err(&fail)?;
            }
            lines.push(format!("skill {plain}: moved to {name}"));
        }
        Ok(lines)
    }

    pub fn install(&self, ask: &Ask) -> Result<Vec<String>, SkillsError> {
        let release = Release::folder()?;
        let shipped = Skills::names(&release);
        let mut lines = if ask.dry {
            Vec::new()
        } else {
            self.carry_prefixed(&release, &shipped)?
        };
        lines.extend(self.retire(ask.dry)?);
        lines.extend(
            shipped
                .iter()
                .filter(|name| {
                    let optional = OPTIONAL.contains(&name.as_str());
                    if optional {
                        ask.extras.contains(&name.as_str())
                    } else {
                        ask.review
                    }
                })
                .map(|name| Skill::new(self.state_dir, name).install(&release, ask))
                .collect::<Result<Vec<_>, _>>()?,
        );
        Ok(lines)
    }

    pub fn retire_installed(&self) -> Result<usize, SkillsError> {
        Ok(self.retire(false)?.len())
    }

    pub fn install_new(&self, release: &Path) -> Result<usize, SkillsError> {
        let ask = Ask {
            force: false,
            dry: false,
            review: true,
            extras: &[],
        };
        let mut installed = 0;
        for name in Skills::names(release) {
            let skill = Skill::new(self.state_dir, &name);
            let new = !OPTIONAL.contains(&name.as_str())
                && matches!(skill.state()?, Link::Missing)
                && (!skill.copy_dir().is_dir() || paths::SESSION_ONLY.contains(&name.as_str()));
            if new {
                skill.install(release, &ask)?;
                installed += 1;
            }
        }
        Ok(installed)
    }

    pub fn link_session_only(&self, release: &Path) -> Result<usize, SkillsError> {
        SessionSkills::new(self.state_dir)
            .link(release)
            .map_err(|why| SkillsError::Io {
                step: "session skills are not linked",
                why,
            })
    }

    pub fn remove_links(&self, dry: bool, which: Which) -> Vec<String> {
        let Some(folder) = claude::skills_folder() else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !which.takes(&name)
                || !matches!(Skill::new(self.state_dir, &name).state(), Ok(Link::Copy))
            {
                continue;
            }
            if dry {
                lines.push(format!("would remove the link of skill {name}"));
            } else {
                match Skill::unlink(&entry.path()) {
                    Ok(()) => lines.push(format!("removed the link of skill {name}")),
                    Err(why) => {
                        lines.push(format!("the link of skill {name} was not removed: {why}"));
                    }
                }
            }
        }
        lines
    }

    pub fn review_names() -> Vec<String> {
        Release::folder()
            .map(|release| {
                Skills::names(&release)
                    .into_iter()
                    .filter(|name| Which::Review.takes(name))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn review_on(&self) -> bool {
        let review = Skills::review_names();
        !review.is_empty()
            && review.iter().all(|name| {
                !matches!(
                    Skill::new(self.state_dir, name).state(),
                    Ok(Link::Missing) | Err(_)
                )
            })
    }

    pub fn installed(&self, name: &str) -> bool {
        matches!(Skill::new(self.state_dir, name).state(), Ok(Link::Copy))
    }
}

#[cfg(test)]
#[path = "tests/skills.rs"]
mod tests;
