//! A PR of yours built on a PR of yours that merged into main moves onto main: GitHub Enterprise deletes the merged
//! branch but does not move the PR built on it. Once that branch is gone from origin, the PR's base is set to main
//! (`gh pr edit --base`), then only its own commits (after the last one it shares with the merged PR) are rebased.
//! A base branch that lives on (an integration branch) keeps its PRs.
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

/// True when origin no longer has `branch`; an Err when git cannot tell (the next check asks again).
fn gone(git: &Git, folder: &Path, branch: &str) -> Result<bool, Failure> {
    let wanted = format!("refs/heads/{branch}");
    git.run(folder, &["ls-remote", "--heads", "origin", &wanted])
        .map(|out| out.trim().is_empty())
        .map_err(|why| {
            refused(format!(
                "cannot tell if {branch} is gone: {}",
                prw_core::git::said(why)
            ))
        })
}

/// The PR is on the deleted branch of a PR of yours that merged into main: its base is set to main now, and the merged
/// PR is returned. None: nothing to change (it is on main, its base lives on, or no merged PR of yours was under it).
pub fn stranded(
    git: &Git,
    folder: &Path,
    repo: &Repo,
    picture: &Picture,
) -> Result<Option<Under>, Failure> {
    let default = default_branch(git, folder);
    if picture.base.is_empty() || picture.base == default || !gone(git, folder, &picture.base)? {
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
