//! An update's merge of the installed skills with the release's. Each skill copy in `<state>/skills/<name>` came from
//! the release's files kept in `<state>/skills-base/<name>`, the merge base. A file you did not touch takes the
//! release's text; one only you changed stays; one both changed is merged by `git merge-file` when the changes are
//! on different lines, else yours stays active and the release's text waits next to it as `<file>.new`.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::statedir::StateDir;

use crate::release;
use crate::skills;

/// A file both you and the release changed on the same lines.
pub struct Clash {
    pub skill: String,
    pub file: String,
}

#[derive(Default)]
pub struct Merged {
    /// Files that took the release's text or were merged with it.
    pub merged: usize,
    pub clashes: Vec<Clash>,
    /// Skills with a copy but no merge base: kept as yours, not merged.
    pub kept: Vec<String>,
}

/// The files under `dir`, relative, without `.DS_Store` and the `.new` files of an earlier clash.
fn files(dir: &Path, under: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            files(&path, under, into);
        } else if name != ".DS_Store" && !name.ends_with(".new") {
            into.push(path.strip_prefix(under).unwrap_or(&path).to_path_buf());
        }
    }
}

fn put(file: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    }
    fs::write(file, bytes).map_err(|why| format!("{}: {why}", file.display()))
}

/// Merge one file: Ok(true) when the copy changed, Err(()) when the changes clash.
fn merge_file(git: Option<&Git>, copy: &Path, base: &Path, new: &Path) -> Result<bool, ()> {
    let git = git.ok_or(())?;
    let args = [
        "merge-file",
        "-p",
        &copy.to_string_lossy(),
        &base.to_string_lossy(),
        &new.to_string_lossy(),
    ];
    let also: Vec<i32> = (1..=127).collect();
    match git.read(copy.parent().unwrap_or(Path::new(".")), &args, &also) {
        Ok((0, merged)) => fs::write(copy, merged).map(|()| true).map_err(|_| ()),
        _ => Err(()),
    }
}

/// A skill the release renamed carries its base along: `skills-base/<old>` becomes `skills-base/<new>` when the release
/// ships the new name and not the old. The copy is yours under the new name; the merge then runs as for any skill.
fn carry_renamed_bases(state_dir: &StateDir, shipped: &[String]) {
    let has = |name: &str| shipped.iter().any(|one| one == name);
    for (old, new) in skills::RENAMED {
        let (was, now) = (
            state_dir.join("skills-base").join(old),
            state_dir.join("skills-base").join(new),
        );
        if has(new) && !has(old) && was.is_dir() && !now.exists() {
            let _ = fs::rename(&was, &now);
        }
    }
}

/// Merge every installed skill with the release at `release_dir`. A skill with no copy is not installed, so not ours to
/// merge; one with a copy and no base is kept as yours and named in `kept`.
pub fn update(state_dir: &StateDir, release_dir: &Path) -> Result<Merged, String> {
    let git = Git::find().ok();
    let ships = release::skills_in(release_dir);
    let mut done = Merged::default();
    let names = skills::names(release_dir);
    carry_renamed_bases(state_dir, &names);
    skills::carry_prefixed(state_dir, release_dir, &names)?;
    for name in names {
        let (copy, base, new) = (
            state_dir.join("skills").join(&name),
            state_dir.join("skills-base").join(&name),
            ships.join(&name),
        );
        if !copy.is_dir() {
            continue;
        }
        if !base.is_dir() {
            done.kept.push(name.clone());
            continue;
        }
        let mut list = Vec::new();
        files(&new, &new, &mut list);
        for rel in &list {
            let (mine, was, now) = (copy.join(rel), base.join(rel), new.join(rel));
            let release_text = fs::read(&now).map_err(|why| format!("{}: {why}", now.display()))?;
            let (yours, before) = (fs::read(&mine).ok(), fs::read(&was).ok());
            if before.as_deref() == Some(release_text.as_slice()) {
                continue;
            }
            let clash = match (&yours, &before) {
                (None, Some(_)) => continue,
                (None, None) => {
                    put(&mine, &release_text)?;
                    done.merged += 1;
                    false
                }
                (Some(yours), _) if *yours == release_text => false,
                (Some(yours), Some(before)) if yours == before => {
                    put(&mine, &release_text)?;
                    done.merged += 1;
                    false
                }
                (Some(_), None) => true,
                (Some(_), Some(_)) => match merge_file(git.as_ref(), &mine, &was, &now) {
                    Ok(_) => {
                        done.merged += 1;
                        false
                    }
                    Err(()) => true,
                },
            };
            if clash {
                let mut waiting = mine.clone().into_os_string();
                waiting.push(".new");
                put(Path::new(&waiting), &release_text)?;
                done.clashes.push(Clash {
                    skill: name.clone(),
                    file: rel.to_string_lossy().replace('\\', "/"),
                });
            }
        }
        done.merged += drop_helpers(&copy, &base, &list);
        fs::remove_dir_all(&base).map_err(|why| format!("{}: {why}", base.display()))?;
        copy_base(&new, &base)?;
    }
    Ok(done)
}

/// The files the release no longer ships (an old helper script): the copy's file goes when you never changed it, and
/// stays when you did. How many went.
fn drop_helpers(copy: &Path, base: &Path, shipped: &[PathBuf]) -> usize {
    let mut was = Vec::new();
    files(base, base, &mut was);
    was.iter()
        .filter(|rel| !shipped.contains(rel))
        .filter(|rel| {
            let (mine, before) = (fs::read(copy.join(rel)), fs::read(base.join(rel)));
            mine.is_ok() && mine.ok() == before.ok()
        })
        .filter(|rel| fs::remove_file(copy.join(rel)).is_ok())
        .count()
}

/// The release's files as the new merge base.
fn copy_base(from: &Path, to: &Path) -> Result<(), String> {
    let mut list = Vec::new();
    files(from, from, &mut list);
    for rel in list {
        let bytes = fs::read(from.join(&rel)).map_err(|why| why.to_string())?;
        put(&to.join(&rel), &bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str =
        "name: ticket-workflow\nline one\nline two\nline three\nline four\nline five\n";

    /// A throwaway state folder and release folder under target/.
    fn world(name: &str) -> (StateDir, PathBuf, PathBuf) {
        let home = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../target/{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        (
            StateDir::new(home.join("state")),
            home.join("release"),
            home,
        )
    }

    fn write(file: PathBuf, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    #[test]
    fn a_skill_the_release_renamed_merges_into_the_copy_using_the_old_base() {
        let (state, release, home) = world("merge-renamed");
        // The copy is yours under the new name; the base is still under the old one.
        write(
            state.join("skills/prw-ticket-workflow/SKILL.md"),
            &OLD.replace("line five", "line five of mine"),
        );
        write(state.join("skills-base/ticket-workflow/SKILL.md"), OLD);
        write(
            release.join("skills-prw/prw-ticket-workflow/SKILL.md"),
            &OLD.replace("line one", "line one of the release"),
        );
        let done = update(&state, &release).unwrap();
        let merged = fs::read_to_string(state.join("skills/prw-ticket-workflow/SKILL.md")).unwrap();
        assert!(
            merged.contains("line one of the release") && merged.contains("line five of mine"),
            "{merged}"
        );
        assert_eq!(
            (done.merged, done.clashes.len(), done.kept.len()),
            (1, 0, 0)
        );
        assert!(
            !state.join("skills-base/ticket-workflow").exists(),
            "the base moved"
        );
        assert!(state
            .join("skills-base/prw-ticket-workflow/SKILL.md")
            .is_file());
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn a_skill_with_a_copy_and_no_base_is_kept_as_yours_and_named() {
        let (state, release, home) = world("merge-no-base");
        write(state.join("skills/pr-fix/SKILL.md"), "mine\n");
        write(release.join("skills/pr-fix/SKILL.md"), "the release\n");
        let done = update(&state, &release).unwrap();
        assert_eq!(done.kept, ["pr-fix"]);
        assert_eq!(
            fs::read_to_string(state.join("skills/pr-fix/SKILL.md")).unwrap(),
            "mine\n"
        );
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn a_skill_with_no_copy_is_not_reported() {
        let (state, release, home) = world("merge-no-copy");
        write(release.join("skills/pr-fix/SKILL.md"), "the release\n");
        let done = update(&state, &release).unwrap();
        assert!(done.kept.is_empty());
        let _ = fs::remove_dir_all(home);
    }
}
