//! An update's merge of the installed skills with the release's. Each skill copy in `<state>/skills/<name>` came from
//! the release's files kept in `<state>/skills-base/<name>`, the merge base. A file you did not touch takes the
//! release's text; one only you changed stays; one both changed is merged by `git merge-file` when the changes are
//! on different lines, else yours stays active and the release's text waits next to it as `<file>.new`.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::statedir::StateDir;

use crate::release::Release;
use crate::skills::{Skills, RENAMED};
use crate::SkillsError;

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

/// The merge of one state folder's skills with a release's.
pub struct Merge<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Merge<'a> {
    pub fn new(state_dir: &'a StateDir) -> Merge<'a> {
        Merge { state_dir }
    }

    /// The files under `dir`, relative, without `.DS_Store` and the `.new` files of an earlier clash.
    fn files(dir: &Path, under: &Path, into: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                Merge::files(&path, under, into);
            } else if name != ".DS_Store" && !name.ends_with(".new") {
                into.push(path.strip_prefix(under).unwrap_or(&path).to_path_buf());
            }
        }
    }

    fn put(file: &Path, bytes: &[u8]) -> Result<(), SkillsError> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(|why| SkillsError::File {
                path: folder.to_path_buf(),
                why,
            })?;
        }
        fs::write(file, bytes).map_err(|why| SkillsError::File {
            path: file.to_path_buf(),
            why,
        })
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
    fn carry_renamed_bases(&self, shipped: &[String]) {
        let has = |name: &str| shipped.iter().any(|one| one == name);
        for (old, new) in RENAMED {
            let (was, now) = (
                self.state_dir.join("skills-base").join(old),
                self.state_dir.join("skills-base").join(new),
            );
            if has(new) && !has(old) && was.is_dir() && !now.exists() {
                let _ = fs::rename(&was, &now);
            }
        }
    }

    /// Merge every installed skill with the release at `release_dir`. A skill with no copy is not installed, so not ours to
    /// merge; one with a copy and no base is kept as yours and named in `kept`.
    pub fn update(&self, release_dir: &Path) -> Result<Merged, SkillsError> {
        let git = Git::find().ok();
        let ships = Release::skills_in(release_dir);
        let mut done = Merged::default();
        let names = Skills::names(release_dir);
        self.carry_renamed_bases(&names);
        Skills::new(self.state_dir).carry_prefixed(release_dir, &names)?;
        for name in names {
            let (copy, base, new) = (
                self.state_dir.join("skills").join(&name),
                self.state_dir.join("skills-base").join(&name),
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
            Merge::files(&new, &new, &mut list);
            for rel in &list {
                let (mine, was, now) = (copy.join(rel), base.join(rel), new.join(rel));
                let release_text = fs::read(&now).map_err(|why| SkillsError::File {
                    path: now.clone(),
                    why,
                })?;
                let (yours, before) = (fs::read(&mine).ok(), fs::read(&was).ok());
                if before.as_deref() == Some(release_text.as_slice()) {
                    continue;
                }
                let clash = match (&yours, &before) {
                    (None, Some(_)) => continue,
                    (None, None) => {
                        Merge::put(&mine, &release_text)?;
                        done.merged += 1;
                        false
                    }
                    (Some(yours), _) if *yours == release_text => false,
                    (Some(yours), Some(before)) if yours == before => {
                        Merge::put(&mine, &release_text)?;
                        done.merged += 1;
                        false
                    }
                    (Some(_), None) => true,
                    (Some(_), Some(_)) => {
                        match Merge::merge_file(git.as_ref(), &mine, &was, &now) {
                            Ok(_) => {
                                done.merged += 1;
                                false
                            }
                            Err(()) => true,
                        }
                    }
                };
                if clash {
                    let mut waiting = mine.clone().into_os_string();
                    waiting.push(".new");
                    Merge::put(Path::new(&waiting), &release_text)?;
                    done.clashes.push(Clash {
                        skill: name.clone(),
                        file: rel.to_string_lossy().replace('\\', "/"),
                    });
                }
            }
            done.merged += Merge::drop_helpers(&copy, &base, &list);
            fs::remove_dir_all(&base).map_err(|why| SkillsError::File {
                path: base.clone(),
                why,
            })?;
            Merge::copy_base(&new, &base)?;
        }
        Ok(done)
    }

    /// The files the release no longer ships (an old helper script): the copy's file goes when you never changed it, and
    /// stays when you did. How many went.
    fn drop_helpers(copy: &Path, base: &Path, shipped: &[PathBuf]) -> usize {
        let mut was = Vec::new();
        Merge::files(base, base, &mut was);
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
    fn copy_base(from: &Path, to: &Path) -> Result<(), SkillsError> {
        let mut list = Vec::new();
        Merge::files(from, from, &mut list);
        for rel in list {
            let bytes = fs::read(from.join(&rel)).map_err(|why| SkillsError::File {
                path: from.join(&rel),
                why,
            })?;
            Merge::put(&to.join(&rel), &bytes)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
