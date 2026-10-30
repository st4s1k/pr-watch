//! PR Watch's own checkouts in the state folder: one clone per repo (`checkouts/.repos/<repo>`) and one worktree per
//! PR (`checkouts/<repo>-<pr>`), detached at the head its owner read. A worktree goes once its PR ended and no
//! session runs in it. Your own folders are never touched.
use std::fs;
use std::path::{Path, PathBuf};

use crate::git::{said, Git};
use crate::paths;
use crate::settings::Repo;

fn clone_dir(state_dir: &Path, repo: &Repo) -> PathBuf {
    paths::checkouts(state_dir).join(".repos").join(&repo.name)
}

/// The worktree of PR `number` of `repo`.
pub fn worktree(state_dir: &Path, repo: &str, number: u64) -> PathBuf {
    paths::checkouts(state_dir).join(format!("{repo}-{number}"))
}

/// The repo's clone, made if it is not there, with `branches` fetched into `refs/remotes/origin/`.
pub fn clone_fetch(
    git: &Git,
    state_dir: &Path,
    repo: &Repo,
    branches: &[&str],
) -> Result<PathBuf, String> {
    let clone = clone_dir(state_dir, repo);
    let broken = |why| format!("{}: {}", repo.name, said(why));
    if !clone.join(".git").exists() {
        let folder = clone.parent().expect("the clones' folder");
        fs::create_dir_all(folder)
            .map_err(|why| format!("cannot make {}: {why}", folder.display()))?;
        let url = format!("https://{}/{}.git", repo.host_or_default(), repo.repo);
        let target = clone.to_string_lossy().into_owned();
        git.run(
            folder,
            &["clone", "--quiet", "--no-checkout", &url, &target],
        )
        .map_err(broken)?;
    }
    let tracking: Vec<String> = branches
        .iter()
        .map(|branch| format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"))
        .collect();
    let mut fetch = vec!["fetch", "--quiet", "origin"];
    fetch.extend(tracking.iter().map(String::as_str));
    git.run(&clone, &fetch).map_err(broken)?;
    Ok(clone)
}

/// True once the repo has its clone: the first worktree makes it.
pub fn has_clone(state_dir: &Path, repo: &Repo) -> bool {
    clone_dir(state_dir, repo).join(".git").exists()
}

/// The worktree of the PR at `head` on `branch`: the clone made and fetched first, the worktree added (or, when it
/// is there and clean, moved to `head`). A worktree with changes that is not at `head` is left as it is: its owner
/// has work in it.
pub fn ensure(
    git: &Git,
    state_dir: &Path,
    repo: &Repo,
    number: u64,
    branch: &str,
    head: &str,
) -> Result<PathBuf, String> {
    let clone = clone_fetch(git, state_dir, repo, &[branch])?;
    let place = worktree(state_dir, &repo.name, number);
    let broken = |why| format!("{}: {}", repo.name, said(why));
    let have = format!("{head}^{{commit}}");
    let target = if !head.is_empty() && git.run(&clone, &["cat-file", "-e", &have]).is_ok() {
        head.to_string()
    } else {
        format!("refs/remotes/origin/{branch}")
    };
    if place.join(".git").exists() {
        let at = git.run(&place, &["rev-parse", "HEAD"]).map_err(broken)?;
        let wanted = git.run(&clone, &["rev-parse", &target]).map_err(broken)?;
        if at != wanted {
            let dirty = git
                .run(&place, &["status", "--porcelain"])
                .map_err(broken)?;
            if !dirty.is_empty() {
                return Err(format!(
                    "{} has changes: its owner is working there",
                    place.display()
                ));
            }
            git.run(&place, &["checkout", "--quiet", "--detach", &target])
                .map_err(broken)?;
        }
        return Ok(place);
    }
    let _ = git.run(&clone, &["worktree", "prune"]);
    let at = place.to_string_lossy().into_owned();
    git.run(
        &clone,
        &["worktree", "add", "--quiet", "--detach", &at, &target],
    )
    .map_err(broken)?;
    Ok(place)
}

/// The worktrees there are: (repo name, PR number, folder).
pub fn all(state_dir: &Path) -> Vec<(String, u64, PathBuf)> {
    let Ok(entries) = fs::read_dir(paths::checkouts(state_dir)) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (repo, number) = name.rsplit_once('-')?;
            Some((repo.to_string(), number.parse().ok()?, entry.path()))
        })
        .collect()
}

/// Remove the worktree of PR `number` of `repo`.
pub fn remove(git: &Git, state_dir: &Path, repo: &Repo, number: u64) -> Result<(), String> {
    drop_worktree(
        git,
        state_dir,
        repo,
        &worktree(state_dir, &repo.name, number),
    )
}

/// A ticket's own worktree, `checkouts/tickets/<repo>-<KEY>`: detached at the repo's default branch, made once and
/// then left as its session has it. The PRs' list (`all`) does not see it.
pub fn for_ticket(git: &Git, state_dir: &Path, repo: &Repo, key: &str) -> Result<PathBuf, String> {
    let clone = clone_fetch(git, state_dir, repo, &[])?;
    let place = ticket_worktree(state_dir, &repo.name, key);
    if place.join(".git").exists() {
        return Ok(place);
    }
    let broken = |why| format!("{}: {}", repo.name, said(why));
    let target = git
        .run(
            &clone,
            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        )
        .unwrap_or_else(|_| "origin/main".into());
    let _ = git.run(&clone, &["worktree", "prune"]);
    let at = place.to_string_lossy().into_owned();
    git.run(
        &clone,
        &["worktree", "add", "--quiet", "--detach", &at, &target],
    )
    .map_err(broken)?;
    Ok(place)
}

pub fn ticket_worktree(state_dir: &Path, repo: &str, key: &str) -> PathBuf {
    paths::checkouts(state_dir)
        .join("tickets")
        .join(format!("{repo}-{key}"))
}

/// Remove a ticket's worktree.
pub fn remove_ticket(git: &Git, state_dir: &Path, repo: &Repo, key: &str) -> Result<(), String> {
    drop_worktree(
        git,
        state_dir,
        repo,
        &ticket_worktree(state_dir, &repo.name, key),
    )
}

fn drop_worktree(git: &Git, state_dir: &Path, repo: &Repo, place: &Path) -> Result<(), String> {
    let clone = clone_dir(state_dir, repo);
    let at = place.to_string_lossy().into_owned();
    if git
        .run(&clone, &["worktree", "remove", "--force", &at])
        .is_err()
    {
        fs::remove_dir_all(place).map_err(|why| format!("cannot remove {at}: {why}"))?;
        let _ = git.run(&clone, &["worktree", "prune"]);
    }
    Ok(())
}
