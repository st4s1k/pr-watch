//! The review skills as you use them: a writable copy of each in `<state>/skills/<name>`, linked from
//! `~/.claude/skills/<name>`, so an edit by you or by any Claude session lands outside the app and stays. The
//! release's files the copy came from wait in `<state>/skills-base/<name>`: the base an update merges against.
//! A folder of your own is never replaced unless you say so. Every skill ships as `prw-<name>`; the plain name is your
//! own small skill, written once from the release's `THIN-SKILL.example.md` when you have none, and never read, moved,
//! replaced or removed again (a `ticket-workflow` of your own included).
//! Four skills (`paths::SESSION_ONLY`) are for the sessions PR Watch starts only: their copy is the same, but their link
//! is in the plugin folder `<state>/session-skills/skills/<name>`, which those sessions get with `--plugin-dir`.
use std::fs;
use std::path::Path;

use prw_core::statedir::StateDir;
use prw_core::{claude, paths};

use crate::release::Release;
use crate::skill::{Link, Skill};
use crate::SkillsError;

/// The skills once shipped under their plain name, now shipped as `prw-<name>`.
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
/// Installed only when asked for: asking is the consent.
pub const OPTIONAL: [&str; 1] = ["prw-ticket-workflow"];

/// Skills a release no longer ships: taken out of an install once (their text moved into another skill).
const RETIRED: [(&str, &str); 1] = [("simple-message", "prw-writing-std")];

/// Skills a release renamed (old name, new name): an update carries the old name's merge base to the new name.
pub const RENAMED: [(&str, &str); 1] = [("ticket-workflow", "prw-ticket-workflow")];

/// What an install is asked to do.
pub struct Ask<'a> {
    pub force: bool,
    pub dry: bool,
    /// The review skills (every skill but the optional ones).
    pub review: bool,
    /// The optional skills to install too.
    pub extras: &'a [&'a str],
}

/// Which of the skill links to take out.
#[derive(Clone, Copy, PartialEq)]
pub enum Which {
    All,
    /// Every skill but the optional ones.
    Review,
    /// The optional ones (prw-ticket-workflow).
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

/// The skills of one state folder.
pub struct Skills<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Skills<'a> {
    pub fn new(state_dir: &'a StateDir) -> Skills<'a> {
        Skills { state_dir }
    }

    /// The skills a release ships: its folders that hold a SKILL.md.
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

    /// The summary lines of the retired skills taken out.
    pub fn retire(&self, dry: bool) -> Result<Vec<String>, SkillsError> {
        let mut lines = Vec::new();
        for (name, into) in RETIRED {
            lines.extend(Skill::new(self.state_dir, name).retire(into, dry)?);
        }
        lines.extend(self.unlink_session_only(dry));
        lines.extend(self.follow_current(dry)?);
        Ok(lines)
    }

    /// An old copy at a plain name that a link of PR Watch still points to (an install before `prw-`) follows the
    /// current text: the copy is moved aside and linked to the `prw-` copy, so the plain link shows the release's text.
    fn follow_current(&self, dry: bool) -> Result<Vec<String>, SkillsError> {
        let Some(folder) = claude::skills_folder() else {
            return Ok(Vec::new());
        };
        let mut lines = Vec::new();
        for plain in PREFIXED {
            let current = format!("prw-{plain}");
            let was = Skill::new(self.state_dir, plain);
            let (old, new) = (
                was.copy_dir(),
                Skill::new(self.state_dir, &current).copy_dir(),
            );
            let pointed = fs::read_link(folder.join(plain)).ok().as_deref() == Some(old.as_path());
            let real = fs::symlink_metadata(&old).is_ok_and(|meta| meta.is_dir());
            if !pointed || !real || !new.is_dir() {
                continue;
            }
            if !dry {
                was.move_aside(&old)?;
                Skill::link(&new, &old).map_err(was.error("not linked to the current copy"))?;
            }
            lines.push(format!("skill {plain}: follows prw-{plain}"));
        }
        Ok(lines)
    }

    /// Links that would shadow the plugin's session-only skills taken out: one in `~/.claude/skills` to PR Watch's copy
    /// of a session-only skill, and one in the plugin folder to a PR Watch copy under another name. A link or folder
    /// of yours stays.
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

    /// The skills an earlier release shipped under a plain name, carried to their `prw-` name: the copy (with your edits)
    /// and its merge base are renamed, and a link PR Watch made at the plain name is taken out. When one was, or a real
    /// folder or a link of yours is there (it served the sessions so far), the new copy is linked, and the small skill
    /// is written at the plain name when nothing is there. Yours stays as it is. A skill you had switched off (nothing at
    /// the plain name) stays off. Done twice, the second changes nothing.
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

    /// The skills asked for, one line each. An optional skill only when named in `extras`.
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

    /// An update takes out the retired skills as `install` does: how many went.
    pub fn retire_installed(&self) -> Result<usize, SkillsError> {
        Ok(self.retire(false)?.len())
    }

    /// An update installs each review skill of the release that has no copy and no link yet: how many. A session-only
    /// skill whose copy is there but whose plugin link is not (an install before the plugin folder) is linked. An
    /// optional skill, a folder of your own and a link elsewhere stay as they are.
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

    /// The skill links PR Watch made (to a copy in the state folder) taken out; the copies stay with your edits.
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
                        lines.push(format!("the link of skill {name} was not removed: {why}"))
                    }
                }
            }
        }
        lines
    }

    /// The review skills the release ships (every skill but the optional ones).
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

    /// True when every review skill of the release is in `~/.claude/skills`: linked to its copy, or a folder of yours.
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

    /// True when skill `name` is linked to its copy in the state folder.
    pub fn installed(&self, name: &str) -> bool {
        matches!(Skill::new(self.state_dir, name).state(), Ok(Link::Copy))
    }
}

#[cfg(test)]
#[path = "tests/skills.rs"]
mod tests;
