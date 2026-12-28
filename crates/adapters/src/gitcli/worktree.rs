use std::path::{Path, PathBuf};

use super::{GitCli, NO_LAZY_FETCH};
use prw_core::git::Failed;

pub(super) struct GitWorktree<'a> {
    pub(super) git: &'a GitCli,
}

impl GitWorktree<'_> {
    pub(super) fn worktrees(&self, dir: &Path) -> Result<Vec<(PathBuf, Option<String>)>, Failed> {
        let listing =
            self.git
                .run_env(dir, &["worktree", "list", "--porcelain"], &[NO_LAZY_FETCH])?;
        let mut found: Vec<(PathBuf, Option<String>)> = Vec::new();
        let mut current: Option<(PathBuf, Option<String>)> = None;
        for line in listing.lines() {
            if let Some(place) = line.strip_prefix("worktree ") {
                if let Some(entry) = current.take() {
                    found.push(entry);
                }
                current = Some((place.into(), None));
            } else if let (Some(reference), Some((_, branch))) =
                (line.strip_prefix("branch "), current.as_mut())
            {
                *branch = Some(reference.to_string());
            } else if line == "bare" || line == "prunable" || line.starts_with("prunable ") {
                current = None;
            }
        }
        if let Some(entry) = current {
            found.push(entry);
        }
        Ok(found)
    }

    pub(super) fn add_worktree(&self, dir: &Path, at: &Path, target: &str) -> Result<(), Failed> {
        let at = at.to_string_lossy();
        self.git.done(
            dir,
            &[
                "worktree",
                "add",
                "--quiet",
                "--detach",
                "--end-of-options",
                &at,
                target,
            ],
        )
    }

    pub(super) fn remove_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed> {
        let at = at.to_string_lossy();
        self.git.done(dir, &["worktree", "remove", "--force", &at])
    }

    pub(super) fn drop_clean_worktree(&self, dir: &Path, at: &Path) -> Result<(), Failed> {
        let at = at.to_string_lossy();
        self.git.done(dir, &["worktree", "remove", &at])
    }

    pub(super) fn prune_worktrees(&self, dir: &Path) {
        if let Err(why) = self.git.run(dir, &["worktree", "prune"]) {
            tracing::warn!(dir = %dir.display(), %why, "git worktree prune failed");
        }
    }

    pub(super) fn repair_worktrees(&self, dir: &Path) -> Result<(), Failed> {
        self.git.done(dir, &["worktree", "repair"])
    }
}
