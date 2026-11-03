//! A PR of yours built on a PR of yours that merged into main moves onto main: GitHub does not move the PR built on
//! the merged one, whether it deletes that branch or not. The PR's base is set to main (`gh pr edit --base`), then only
//! its own commits (after the last one it shares with the merged PR) are rebased. A base with an open PR, or whose
//! newest PR is someone else's or not merged into main, is never changed.
use std::path::Path;

use prw_core::git::Git;
use prw_core::log;
use prw_core::settings::Repo;
use prw_core::wire::{refused, Failure};
use prw_pr::picture::Picture;

use crate::github;

/// The merged PR under a stranded one, and the branch the stranded one now has as its base.
pub struct Under {
    pub number: u64,
    pub head: String,
    pub default: String,
}

/// The repo's default branch as the clone knows it.
fn default_branch(git: &Git, folder: &Path) -> String {
    git.run(
        folder,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    )
    .ok()
    .and_then(|name| name.strip_prefix("origin/").map(String::from))
    .unwrap_or_else(|| "main".into())
}

/// The PR is on the branch of a PR of yours that merged into main (the branch may be deleted or live on): its base is
/// set to main now, and the merged PR is returned. None: nothing to change (it is on main, its base is open or someone
/// else's, or no merged PR of yours was under it).
pub fn stranded(
    git: &Git,
    folder: &Path,
    repo: &Repo,
    picture: &Picture,
) -> Result<Option<Under>, Failure> {
    let default = default_branch(git, folder);
    if picture.base.is_empty() || picture.base == default {
        return Ok(None);
    }
    let found = github::merged_under(repo, &picture.base, &default).map_err(|why| {
        refused(format!(
            "{}: no answer about {}: {why}",
            picture.key, picture.base
        ))
    })?;
    let Some((number, head)) = found else {
        return Ok(None);
    };
    let (_, own) = prw_push::split(&picture.key)?;
    github::set_base(repo, own, &default).map_err(|why| {
        refused(format!(
            "{}: #{number} merged, but its base stays {}: {why}",
            picture.key, picture.base
        ))
    })?;
    log::action(&format!(
        "{}: base set to {default} after #{number} merged",
        picture.key
    ));
    Ok(Some(Under {
        number,
        head,
        default,
    }))
}

/// The last commit `head` shares with the merged PR's last head: the PR's own commits come after it. None when git
/// does not know that head (then all that main lacks moves).
pub fn shared(git: &Git, folder: &Path, head: &str, merged: &str) -> Option<String> {
    git.run(folder, &["merge-base", head, merged]).ok()
}
