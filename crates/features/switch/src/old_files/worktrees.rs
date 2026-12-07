use std::fs;
use std::path::{Path, PathBuf};

use prw_core::git::{self, Files, Git};
use prw_core::GitError;
use prw_types::statedir::StateDir;

use super::tally::Tally;
use crate::Error;

const FOLDERS: [&str; 3] = [".dev", ".passes", ".private"];

pub struct Worktrees<'a> {
    state_dir: &'a StateDir,
    git: Option<&'a dyn Git>,
}

impl<'a> Worktrees<'a> {
    pub fn new(state_dir: &'a StateDir, git: Option<&'a dyn Git>) -> Self {
        Self { state_dir, git }
    }

    pub fn found(&self) -> Vec<PathBuf> {
        let mut worktrees: Vec<PathBuf> = FOLDERS
            .iter()
            .flat_map(|folder| {
                fs::read_dir(self.state_dir.checkouts().join(folder))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path())
            })
            .filter(|path| fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir()))
            .collect();
        worktrees.sort();
        worktrees
    }

    fn clone_of(worktree: &Path) -> Result<PathBuf, Error> {
        let text = fs::read_to_string(worktree.join(".git")).map_err(|_| Error::NotAWorktree)?;
        let git_dir = text
            .trim()
            .strip_prefix("gitdir:")
            .map(|dir| worktree.join(dir.trim()))
            .ok_or(Error::NoRepository)?;
        let common = git_dir
            .parent()
            .and_then(Path::parent)
            .ok_or(Error::RepositoryGone)?;
        let clone = if common.file_name().is_some_and(|name| name == ".git") {
            common.parent().unwrap_or(common)
        } else {
            common
        };
        clone
            .is_dir()
            .then(|| clone.to_path_buf())
            .ok_or_else(|| Error::CloneGone(clone.to_path_buf()))
    }

    fn work(git: &dyn Git, worktree: &Path) -> Option<String> {
        match git.files(worktree, Files::Changed) {
            Ok(changed) if changed.is_empty() => {}
            Ok(_) => return Some("it has a change".into()),
            Err(failed) => return Some(format!("git status failed: {}", git::said(failed))),
        }
        match git.unpushed(worktree) {
            Ok(false) => None,
            Ok(true) => Some("it has a commit on no remote branch".into()),
            Err(failed) => Some(format!("git rev-list failed: {}", git::said(failed))),
        }
    }

    fn folder_bytes(path: &Path) -> u64 {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| {
                let path = entry.path();
                match fs::symlink_metadata(&path) {
                    Ok(meta) if meta.is_dir() => Self::folder_bytes(&path),
                    Ok(meta) => meta.len(),
                    Err(_) => 0,
                }
            })
            .sum()
    }

    pub fn remove(&self, dry: bool) -> (Tally, Vec<String>) {
        let mut tally = Tally::default();
        let mut lines = Vec::new();
        for worktree in self.found() {
            let shown = worktree.display();
            let Some(git) = self.git else {
                lines.push(format!("worktree kept, {}: {shown}", GitError::NoGit));
                continue;
            };
            let clone = match Self::clone_of(&worktree) {
                Ok(clone) => clone,
                Err(why) => {
                    lines.push(format!("worktree kept, {why}: {shown}"));
                    continue;
                }
            };
            if let Some(why) = Self::work(git, &worktree) {
                lines.push(format!("worktree kept, {why}: {shown}"));
                continue;
            }
            if dry {
                lines.push(format!(
                    "worktree would be removed: {shown} ({})",
                    Tally::size(Self::folder_bytes(&worktree))
                ));
                continue;
            }
            let bytes = Self::folder_bytes(&worktree);
            match git.drop_clean_worktree(&clone, &worktree) {
                Ok(()) => {
                    tally.deleted += 1;
                    tally.bytes += bytes;
                }
                Err(failed) => lines.push(format!(
                    "worktree kept, git would not remove it ({}): {shown}",
                    git::said(failed)
                )),
            }
        }
        if !dry {
            for folder in FOLDERS {
                let _ = fs::remove_dir(self.state_dir.checkouts().join(folder));
            }
        }
        (tally, lines)
    }
}

#[cfg(test)]
#[path = "../tests/worktrees.rs"]
mod tests;
