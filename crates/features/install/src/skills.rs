//! The review skills as you use them: a writable copy of each in `<state>/skills/<name>`, linked from
//! `~/.claude/skills/<name>`, so an edit by you or by any Claude session lands outside the app and stays. The
//! release's files the copy came from wait in `<state>/skills-base/<name>`: the base an update merges against.
//! A folder of your own is never replaced unless you say so. Every skill ships as `prw-<name>`; the plain name is your
//! own small skill, written once from the release's `THIN-SKILL.example.md` when you have none, and never read, moved,
//! replaced or removed again (a `ticket-workflow` of your own included).
//! Four skills (`paths::SESSION_ONLY`) are for the sessions PR Watch starts only: their copy is the same, but their link
//! is in the plugin folder `<state>/session-skills/skills/<name>`, which those sessions get with `--plugin-dir`.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::statedir::StateDir;
use prw_core::{claude, clock, paths};

use crate::release;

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
/// The small skill a release offers beside a skill: it loads the shipped one.
const THIN: &str = "THIN-SKILL.example.md";
/// Installed only when asked for: asking is the consent.
pub const OPTIONAL: [&str; 1] = ["prw-ticket-workflow"];

/// What an install is asked to do.
pub struct Ask<'a> {
    pub force: bool,
    pub dry: bool,
    /// The review skills (every skill but the optional ones).
    pub review: bool,
    /// The optional skills to install too.
    pub extras: &'a [&'a str],
}

/// How `~/.claude/skills/<name>` stands.
enum Link {
    Missing,
    /// A link to its copy in the state folder.
    Copy,
    /// A real folder: a skill of your own.
    Folder,
    /// A link somewhere else: also yours.
    Elsewhere(PathBuf),
}

fn copy_dir(state_dir: &StateDir, name: &str) -> PathBuf {
    state_dir.join("skills").join(name)
}

fn base_dir(state_dir: &StateDir, name: &str) -> PathBuf {
    state_dir.join("skills-base").join(name)
}

/// Where the link of skill `name` is: `~/.claude/skills/<name>`, or the plugin folder for a session-only skill.
fn link_path(state_dir: &StateDir, name: &str) -> Result<PathBuf, String> {
    if paths::SESSION_ONLY.contains(&name) {
        return Ok(state_dir.session_skills().join("skills").join(name));
    }
    claude::skills_folder()
        .map(|folder| folder.join(name))
        .ok_or_else(|| "your home folder is not known".into())
}

fn state(state_dir: &StateDir, name: &str) -> Result<Link, String> {
    let target = link_path(state_dir, name)?;
    let Ok(meta) = fs::symlink_metadata(&target) else {
        return Ok(Link::Missing);
    };
    if !meta.file_type().is_symlink() {
        return Ok(Link::Folder);
    }
    let to = fs::read_link(&target).map_err(|why| why.to_string())?;
    Ok(if to == copy_dir(state_dir, name) {
        Link::Copy
    } else {
        Link::Elsewhere(to)
    })
}

/// The skills a release ships: its folders that hold a SKILL.md.
pub fn names(release: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(release::skills_in(release))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    found.sort();
    found
}

/// Every file under `from`, copied to `to` with its relative path.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_name().to_string_lossy() == ".DS_Store" {
            continue;
        }
        if source.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(to: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

#[cfg(windows)]
fn link(to: &Path, at: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(to, at)
}

#[cfg(unix)]
fn unlink(at: &Path) -> std::io::Result<()> {
    fs::remove_file(at)
}

#[cfg(windows)]
fn unlink(at: &Path) -> std::io::Result<()> {
    fs::remove_dir(at)
}

/// `~/.claude/skills/<name>`, a real folder, moved to `~/.claude/skill-backups/<name>-<time>`.
fn move_aside(name: &str, at: &Path) -> Result<PathBuf, String> {
    let backups = claude::folder()
        .ok_or("your home folder is not known")?
        .join("skill-backups");
    let moved = backups.join(format!(
        "{name}-{}",
        clock::stamp(clock::now()).replace([':', '-', ' '], "")
    ));
    fs::create_dir_all(&backups)
        .and_then(|()| fs::rename(at, &moved))
        .map_err(|why| format!("skill {name}: the old folder is not moved: {why}"))?;
    Ok(moved)
}

fn install_one(
    state_dir: &StateDir,
    release: &Path,
    name: &str,
    ask: &Ask,
) -> Result<String, String> {
    let (at, now) = (link_path(state_dir, name)?, state(state_dir, name)?);
    if matches!(now, Link::Folder) && !ask.force {
        return Ok(format!(
            "skill {name}: {} is a real folder, left alone (use --force to replace it)",
            at.display()
        ));
    }
    let copy = copy_dir(state_dir, name);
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
            let to = move_aside(name, &at)?;
            said = format!("skill {name}: old folder moved to {}; ", to.display());
        }
        Link::Elsewhere(_) => {
            unlink(&at).map_err(|why| format!("skill {name}: the link is not removed: {why}"))?;
        }
        Link::Copy | Link::Missing => {}
    }
    let source = release::skills_in(release).join(name);
    let fail = |why: std::io::Error| format!("skill {name}: not installed: {why}");
    if !copy.is_dir() {
        copy_tree(&source, &copy).map_err(fail)?;
        copy_tree(&source, &base_dir(state_dir, name)).map_err(fail)?;
    }
    Skill { state_dir, name }.link_copy()?;
    write_small(release, name).map_err(fail)?;
    Ok(format!("{said}skill {name} installed"))
}

/// One skill of the state folder.
struct Skill<'a> {
    state_dir: &'a StateDir,
    name: &'a str,
}

impl Skill<'_> {
    /// Its copy linked where it is loaded from, when nothing is there yet; the plugin folder written for a
    /// session-only skill.
    fn link_copy(&self) -> Result<(), String> {
        let name = self.name;
        let (at, copy) = (
            link_path(self.state_dir, name)?,
            copy_dir(self.state_dir, name),
        );
        let fail = |why: std::io::Error| format!("skill {name}: not linked: {why}");
        if fs::symlink_metadata(&at).is_err() {
            fs::create_dir_all(at.parent().unwrap_or(&at))
                .and_then(|()| link(&copy, &at))
                .map_err(fail)?;
        }
        if paths::SESSION_ONLY.contains(&name) {
            write_plugin(self.state_dir).map_err(fail)?;
        }
        Ok(())
    }
}

/// The small skill of `prw-<plain>`: the release's example, a real folder `~/.claude/skills/<plain>`, written when
/// nothing is at that name. Yours from then on: an install or an update never touches it again.
fn write_small(release: &Path, name: &str) -> std::io::Result<()> {
    let Some(plain) = name.strip_prefix("prw-") else {
        return Ok(());
    };
    let example = release::skills_in(release).join(name).join(THIN);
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
fn write_plugin(state_dir: &StateDir) -> std::io::Result<()> {
    let manifest = state_dir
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

/// Skills a release no longer ships: taken out of an install once (their text moved into another skill).
const RETIRED: [(&str, &str); 1] = [("simple-message", "prw-writing-std")];

/// Skills a release renamed (old name, new name): an update carries the old name's merge base to the new name.
pub const RENAMED: [(&str, &str); 1] = [("ticket-workflow", "prw-ticket-workflow")];

/// True when the two folders hold the same files with the same bytes.
fn same_tree(a: &Path, b: &Path) -> bool {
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
                    same_tree(x, y)
                } else {
                    fs::read(x).ok() == fs::read(y).ok()
                }
        })
}

/// A retired skill taken out: its link, its copy and its base. A copy you edited, or a real folder, is moved aside.
fn retire_one(
    state_dir: &StateDir,
    name: &str,
    into: &str,
    dry: bool,
) -> Result<Option<String>, String> {
    let at = link_path(state_dir, name)?;
    let copy = copy_dir(state_dir, name);
    let now = state(state_dir, name)?;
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
            let to = move_aside(name, &at)?;
            said = format!("{said}; your folder moved to {}", to.display());
        }
        Link::Copy | Link::Elsewhere(_) => {
            unlink(&at).map_err(|why| format!("skill {name}: the link is not removed: {why}"))?;
        }
        Link::Missing => {}
    }
    if copy.is_dir() {
        let edited = !same_tree(&copy, &base_dir(state_dir, name));
        if edited {
            let to = move_aside(name, &copy)?;
            said = format!("{said}; your edited copy moved to {}", to.display());
        } else {
            fs::remove_dir_all(&copy)
                .map_err(|why| format!("skill {name}: the copy is not removed: {why}"))?;
        }
    }
    let _ = fs::remove_dir_all(base_dir(state_dir, name));
    Ok(Some(said))
}

/// The summary lines of the retired skills taken out.
fn retire(state_dir: &StateDir, dry: bool) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    for (name, into) in RETIRED {
        lines.extend(retire_one(state_dir, name, into, dry)?);
    }
    Ok(lines)
}

/// The skills an earlier release shipped under a plain name, carried to their `prw-` name: the copy (with your edits)
/// and its merge base are renamed, and a link PR Watch made at the plain name is taken out. When one was, or a real
/// folder or a link of yours is there (it served the sessions so far), the new copy is linked, and the small skill
/// is written at the plain name when nothing is there. Yours stays as it is. A skill you had switched off (nothing at
/// the plain name) stays off. Done twice, the second changes nothing.
pub fn carry_prefixed(
    state_dir: &StateDir,
    release: &Path,
    shipped: &[String],
) -> Result<Vec<String>, String> {
    let has = |name: &str| shipped.iter().any(|one| one == name);
    let mut lines = Vec::new();
    for plain in PREFIXED {
        let name = format!("prw-{plain}");
        let (old, new) = (copy_dir(state_dir, plain), copy_dir(state_dir, &name));
        if !has(&name) || has(plain) || !old.is_dir() || new.exists() {
            continue;
        }
        let fail = |why: std::io::Error| format!("skill {plain}: not moved to {name}: {why}");
        fs::rename(&old, &new).map_err(fail)?;
        let (was, now) = (base_dir(state_dir, plain), base_dir(state_dir, &name));
        if was.is_dir() && !now.exists() {
            fs::rename(&was, &now).map_err(fail)?;
        }
        let earlier = claude::skills_folder()
            .map(|folder| folder.join(plain))
            .into_iter()
            .chain([state_dir.session_skills().join("skills").join(plain)]);
        let mut unlinked = false;
        for at in earlier {
            if fs::read_link(&at).ok().as_deref() == Some(old.as_path()) {
                unlink(&at).map_err(fail)?;
                unlinked = true;
            }
        }
        let yours = claude::skills_folder()
            .is_some_and(|folder| fs::symlink_metadata(folder.join(plain)).is_ok());
        if unlinked || yours {
            Skill {
                state_dir,
                name: &name,
            }
            .link_copy()?;
            write_small(release, &name).map_err(fail)?;
        }
        lines.push(format!("skill {plain}: moved to {name}"));
    }
    Ok(lines)
}

/// The skills asked for, one line each. An optional skill only when named in `extras`.
pub fn install(state_dir: &StateDir, ask: &Ask) -> Result<Vec<String>, String> {
    let release = release::folder()?;
    let shipped = names(&release);
    let mut lines = if ask.dry {
        Vec::new()
    } else {
        carry_prefixed(state_dir, &release, &shipped)?
    };
    lines.extend(retire(state_dir, ask.dry)?);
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
            .map(|name| install_one(state_dir, &release, name, ask))
            .collect::<Result<Vec<_>, _>>()?,
    );
    Ok(lines)
}

/// An update takes out the retired skills as `install` does: how many went.
pub fn retire_installed(state_dir: &StateDir) -> Result<usize, String> {
    Ok(retire(state_dir, false)?.len())
}

/// An update installs each review skill of the release that has no copy and no link yet: how many. A session-only
/// skill whose copy is there but whose plugin link is not (an install before the plugin folder) is linked. An optional
/// skill, a folder of your own and a link elsewhere stay as they are.
pub fn install_new(state_dir: &StateDir, release: &Path) -> Result<usize, String> {
    let ask = Ask {
        force: false,
        dry: false,
        review: true,
        extras: &[],
    };
    let mut installed = 0;
    for name in names(release) {
        let new = !OPTIONAL.contains(&name.as_str())
            && matches!(state(state_dir, &name)?, Link::Missing)
            && (!copy_dir(state_dir, &name).is_dir()
                || paths::SESSION_ONLY.contains(&name.as_str()));
        if new {
            install_one(state_dir, release, &name, &ask)?;
            installed += 1;
        }
    }
    Ok(installed)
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

/// The skill links PR Watch made (to a copy in the state folder) taken out; the copies stay with your edits.
pub fn remove_links(state_dir: &StateDir, dry: bool, which: Which) -> Vec<String> {
    let Some(folder) = claude::skills_folder() else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !which.takes(&name) || !matches!(state(state_dir, &name), Ok(Link::Copy)) {
            continue;
        }
        if dry {
            lines.push(format!("would remove the link of skill {name}"));
        } else {
            match unlink(&entry.path()) {
                Ok(()) => lines.push(format!("removed the link of skill {name}")),
                Err(why) => lines.push(format!("the link of skill {name} was not removed: {why}")),
            }
        }
    }
    lines
}

/// The review skills the release ships (every skill but the optional ones).
pub fn review_names() -> Vec<String> {
    release::folder()
        .map(|release| {
            names(&release)
                .into_iter()
                .filter(|name| Which::Review.takes(name))
                .collect()
        })
        .unwrap_or_default()
}

/// True when every review skill of the release is in `~/.claude/skills`: linked to its copy, or a folder of yours.
pub fn review_on(state_dir: &StateDir) -> bool {
    let review = review_names();
    !review.is_empty()
        && review
            .iter()
            .all(|name| !matches!(state(state_dir, name), Ok(Link::Missing) | Err(_)))
}

/// True when skill `name` is linked to its copy in the state folder.
pub fn installed(state_dir: &StateDir, name: &str) -> bool {
    matches!(state(state_dir, name), Ok(Link::Copy))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test only touches HOME: a throwaway home under target/, with the state folder in it.
    fn home(name: &str) -> (PathBuf, StateDir, std::sync::MutexGuard<'static, ()>) {
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let home = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../target/{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let state = StateDir::new(home.join("state"));
        fs::create_dir_all(home.join(".claude/skills")).unwrap();
        fs::create_dir_all(&state).unwrap();
        std::env::set_var("HOME", &home);
        (home, state, guard)
    }

    fn stale(state: &StateDir, name: &str, mine: bool) {
        for top in ["skills", "skills-base"] {
            fs::create_dir_all(state.join(top).join(name)).unwrap();
            fs::write(
                state.join(top).join(name).join("SKILL.md"),
                "Moved into writing-std.\n",
            )
            .unwrap();
        }
        if mine {
            fs::write(state.join("skills").join(name).join("SKILL.md"), "mine\n").unwrap();
        }
        link(
            &state.join("skills").join(name),
            &link_path(state, name).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn an_install_removes_a_retired_skill_once_and_leaves_the_others() {
        let (home, state, _one) = home("retire");
        stale(&state, "simple-message", false);
        stale(&state, "prw-pr-review", false);
        let lines = retire(&state, false).unwrap();
        assert_eq!(
            lines,
            ["skill simple-message: removed (moved into prw-writing-std)"]
        );
        assert!(fs::symlink_metadata(link_path(&state, "simple-message").unwrap()).is_err());
        assert!(!state.join("skills/simple-message").exists());
        assert!(!state.join("skills-base/simple-message").exists());
        assert!(installed(&state, "prw-pr-review"), "the other skills stay");
        assert!(
            retire(&state, false).unwrap().is_empty(),
            "once, not at every install"
        );
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn an_edited_copy_of_a_retired_skill_is_moved_aside_not_lost() {
        let (home, state, _one) = home("retire-edited");
        stale(&state, "simple-message", true);
        let lines = retire(&state, false).unwrap();
        assert!(lines[0].contains("your edited copy moved to"), "{lines:?}");
        let backups = home.join(".claude/skill-backups");
        let kept: Vec<_> = fs::read_dir(&backups).unwrap().flatten().collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            fs::read_to_string(kept[0].path().join("SKILL.md")).unwrap(),
            "mine\n"
        );
        assert!(fs::symlink_metadata(link_path(&state, "simple-message").unwrap()).is_err());
        let _ = fs::remove_dir_all(home);
    }
}
