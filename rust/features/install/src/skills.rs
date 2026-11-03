//! The review skills as you use them: a writable copy of each in `<state>/skills/<name>`, linked from
//! `~/.claude/skills/<name>`, so an edit by you or by any Claude session lands outside the app and stays. The
//! release's files the copy came from wait in `<state>/skills-base/<name>`: the base an update merges against.
//! A folder of your own is never replaced unless you say so; a write-ticket you already have stays yours and is used.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::{claude, clock};

use crate::release;

/// A folder of your own of one of these names stays yours and is used, even with `--force`.
const KEPT: [&str; 1] = ["write-ticket"];
/// Installed only when asked for: asking is the consent.
pub const OPTIONAL: [&str; 1] = ["ticket-workflow"];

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

fn copy_dir(state_dir: &Path, name: &str) -> PathBuf {
    state_dir.join("skills").join(name)
}

fn base_dir(state_dir: &Path, name: &str) -> PathBuf {
    state_dir.join("skills-base").join(name)
}

fn link_path(name: &str) -> Result<PathBuf, String> {
    claude::skills_folder()
        .map(|folder| folder.join(name))
        .ok_or_else(|| "your home folder is not known".into())
}

fn state(state_dir: &Path, name: &str) -> Result<Link, String> {
    let target = link_path(name)?;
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

/// What `carry` copies from the folder moved aside: the files the release's copy lacks (your TEAM.md and the like).
fn carry(moved: &Path, folder: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(moved)?.flatten() {
        let (source, target) = (entry.path(), folder.join(entry.file_name()));
        if source.is_dir() {
            carry(&source, &target)?;
        } else if !target.exists() {
            fs::create_dir_all(folder)?;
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
    state_dir: &Path,
    release: &Path,
    name: &str,
    ask: &Ask,
    optional: bool,
) -> Result<String, String> {
    let (at, now) = (link_path(name)?, state(state_dir, name)?);
    let yours = matches!(now, Link::Folder | Link::Elsewhere(_));
    if yours && KEPT.contains(&name) {
        return Ok(format!(
            "skill {name}: yours, kept and used in place of PR Watch's"
        ));
    }
    if matches!(now, Link::Folder) && !(ask.force || optional) {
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
    let mut moved: Option<PathBuf> = None;
    match now {
        Link::Folder => {
            let to = move_aside(name, &at)?;
            said = format!("skill {name}: old folder moved to {}; ", to.display());
            moved = Some(to);
        }
        Link::Elsewhere(to) => {
            unlink(&at).map_err(|why| format!("skill {name}: the link is not removed: {why}"))?;
            moved = Some(to);
        }
        Link::Copy | Link::Missing => {}
    }
    let source = release::skills_in(release).join(name);
    let fail = |why: std::io::Error| format!("skill {name}: not installed: {why}");
    if !copy.is_dir() {
        copy_tree(&source, &copy).map_err(fail)?;
        copy_tree(&source, &base_dir(state_dir, name)).map_err(fail)?;
    }
    if optional {
        if let Some(moved) = moved.filter(|moved| moved.is_dir()) {
            carry(&moved, &copy).map_err(fail)?;
        }
    }
    if fs::symlink_metadata(&at).is_err() {
        fs::create_dir_all(at.parent().unwrap_or(&at))
            .and_then(|()| link(&copy, &at))
            .map_err(fail)?;
    }
    Ok(format!("{said}skill {name} installed"))
}

/// Skills a release no longer ships: taken out of an install once (their text moved into another skill).
const RETIRED: [(&str, &str); 1] = [("simple-message", "writing-std")];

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
    state_dir: &Path,
    name: &str,
    into: &str,
    dry: bool,
) -> Result<Option<String>, String> {
    let at = link_path(name)?;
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
fn retire(state_dir: &Path, dry: bool) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    for (name, into) in RETIRED {
        lines.extend(retire_one(state_dir, name, into, dry)?);
    }
    Ok(lines)
}

/// The skills asked for, one line each. An optional skill only when named in `extras`.
pub fn install(state_dir: &Path, ask: &Ask) -> Result<Vec<String>, String> {
    let release = release::folder()?;
    let mut lines = retire(state_dir, ask.dry)?;
    lines.extend(
        names(&release)
            .iter()
            .filter(|name| {
                let optional = OPTIONAL.contains(&name.as_str());
                if optional {
                    ask.extras.contains(&name.as_str())
                } else {
                    ask.review
                }
            })
            .map(|name| {
                let optional = OPTIONAL.contains(&name.as_str());
                install_one(state_dir, &release, name, ask, optional)
            })
            .collect::<Result<Vec<_>, _>>()?,
    );
    Ok(lines)
}

/// An update takes out the retired skills as `install` does: how many went.
pub fn retire_installed(state_dir: &Path) -> Result<usize, String> {
    Ok(retire(state_dir, false)?.len())
}

/// An update installs each review skill of the release that has no copy and no link yet: how many. An optional skill,
/// a folder of your own and a link elsewhere stay as they are.
pub fn install_new(state_dir: &Path, release: &Path) -> Result<usize, String> {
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
            && !copy_dir(state_dir, &name).is_dir();
        if new {
            install_one(state_dir, release, &name, &ask, false)?;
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
    /// The optional ones (ticket-workflow).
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
pub fn remove_links(state_dir: &Path, dry: bool, which: Which) -> Vec<String> {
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
pub fn review_on(state_dir: &Path) -> bool {
    let review = review_names();
    !review.is_empty()
        && review
            .iter()
            .all(|name| !matches!(state(state_dir, name), Ok(Link::Missing) | Err(_)))
}

/// True when skill `name` is linked to its copy in the state folder.
pub fn installed(state_dir: &Path, name: &str) -> bool {
    matches!(state(state_dir, name), Ok(Link::Copy))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test only touches HOME: a throwaway home under target/, with the state folder in it.
    fn home(name: &str) -> (PathBuf, PathBuf, std::sync::MutexGuard<'static, ()>) {
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let home = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let state = home.join("state");
        fs::create_dir_all(home.join(".claude/skills")).unwrap();
        fs::create_dir_all(&state).unwrap();
        std::env::set_var("HOME", &home);
        (home, state, guard)
    }

    fn stale(state: &Path, name: &str, mine: bool) {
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
        link(&state.join("skills").join(name), &link_path(name).unwrap()).unwrap();
    }

    #[test]
    fn an_install_removes_a_retired_skill_once_and_leaves_the_others() {
        let (home, state, _one) = home("retire");
        stale(&state, "simple-message", false);
        stale(&state, "pr-review", false);
        let lines = retire(&state, false).unwrap();
        assert_eq!(
            lines,
            ["skill simple-message: removed (moved into writing-std)"]
        );
        assert!(fs::symlink_metadata(link_path("simple-message").unwrap()).is_err());
        assert!(!state.join("skills/simple-message").exists());
        assert!(!state.join("skills-base/simple-message").exists());
        assert!(installed(&state, "pr-review"), "the other skills stay");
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
        assert!(fs::symlink_metadata(link_path("simple-message").unwrap()).is_err());
        let _ = fs::remove_dir_all(home);
    }
}
