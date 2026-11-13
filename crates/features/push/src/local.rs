//! Your own checkout of a repo (the repo's `folder`, when set) and a push of a PR's branch. Before the push: your local
//! branch with commits that are not on GitHub, a checkout of it with uncommitted changes, or a rebase of it under way
//! forbid the push (it waits, and the card says why). After the push: your local branch moves to the pushed head when
//! it sits at the head the push read, every checkout of it is clean and no rebase of it runs (looked at again after the
//! fetch); a checkout of it is moved with `git reset --keep`, a branch no checkout holds with `git update-ref`.
//! Anything else is left alone, and nothing else in your folder is touched.
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::settings::Repo;

/// A commit PR Watch's partial clone lacks is never fetched to answer: it is not on GitHub's branch.
const NO_LAZY_FETCH: (&str, &str) = ("GIT_NO_LAZY_FETCH", "1");

fn ask(git: &Git, dir: &Path, args: &[&str]) -> Option<String> {
    git.run_env(dir, args, &[NO_LAZY_FETCH]).ok()
}

/// Your folder of the repo, when one is set with it and it is there.
fn folder_of(repo: &Repo) -> Option<PathBuf> {
    (!repo.folder.is_empty())
        .then(|| repo.your_folder())
        .flatten()
}

fn tip(git: &Git, folder: &Path, branch: &str) -> Option<String> {
    ask(
        git,
        folder,
        &[
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/heads/{branch}"),
        ],
    )
    .filter(|sha| !sha.is_empty())
}

/// Each worktree of your folder with the branch it has checked out.
fn worktrees(git: &Git, folder: &Path) -> Vec<(PathBuf, Option<String>)> {
    let listing = ask(git, folder, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    let mut found: Vec<(PathBuf, Option<String>)> = Vec::new();
    for line in listing.lines() {
        if let Some(place) = line.strip_prefix("worktree ") {
            found.push((place.into(), None));
        } else if let (Some(reference), Some(last)) =
            (line.strip_prefix("branch "), found.last_mut())
        {
            last.1 = Some(reference.to_string());
        }
    }
    found
}

/// The worktrees of your folder that have this branch checked out.
fn checkouts(git: &Git, folder: &Path, branch: &str) -> Vec<PathBuf> {
    let reference = format!("refs/heads/{branch}");
    worktrees(git, folder)
        .into_iter()
        .filter(|(_, held)| held.as_deref() == Some(reference.as_str()))
        .map(|(place, _)| place)
        .collect()
}

/// True while a rebase of this branch of yours runs in a worktree (its HEAD is detached then).
fn rebasing(git: &Git, folder: &Path, branch: &str) -> bool {
    let reference = format!("refs/heads/{branch}");
    worktrees(git, folder).iter().any(|(place, _)| {
        ["rebase-merge", "rebase-apply"].iter().any(|state| {
            ask(
                git,
                place,
                &["rev-parse", "--git-path", &format!("{state}/head-name")],
            )
            .and_then(|path| std::fs::read_to_string(place.join(path)).ok())
            .is_some_and(|name| name.trim() == reference)
        })
    })
}

fn dirty(git: &Git, places: &[PathBuf]) -> bool {
    places.iter().any(|place| {
        ask(
            git,
            place,
            &["status", "--porcelain", "--untracked-files=no"],
        )
        .is_none_or(|changes| !changes.is_empty())
    })
}

/// Why your own checkout forbids a push of `branch` now, if it does. `clone` has the commits on GitHub (the PR's
/// worktree): a local tip it lacks, or one that is in neither of `heads` (the staged head and the origin head it read,
/// they differ after a rebase), has commits that are not there.
pub fn problem(
    git: &Git,
    repo: &Repo,
    (clone, branch, heads): (&Path, &str, [&str; 2]),
) -> Option<String> {
    let folder = folder_of(repo)?;
    if let Some(local) = tip(git, &folder, branch) {
        let within = |head: &str| {
            local == head
                || git
                    .run(clone, &["merge-base", "--is-ancestor", &local, head])
                    .is_ok()
        };
        if !heads.iter().any(|head| within(head)) {
            return Some(format!(
                "your local branch {branch} has commits not on GitHub"
            ));
        }
    }
    if dirty(git, &checkouts(git, &folder, branch)) {
        return Some(format!("your checkout of {branch} has uncommitted changes"));
    }
    rebasing(git, &folder, branch).then(|| format!("you are rebasing {branch} in your checkout"))
}

/// The checkouts of your branch when it sits at `old`, none has uncommitted changes and no rebase of it runs.
fn untouched(git: &Git, folder: &Path, branch: &str, old: &str) -> Option<Vec<PathBuf>> {
    let places = checkouts(git, folder, branch);
    (tip(git, folder, branch).as_deref() == Some(old)
        && !dirty(git, &places)
        && !rebasing(git, folder, branch))
    .then_some(places)
}

/// After the push of `new` over `old`: true when your local branch went to the new head.
pub fn follow(git: &Git, repo: &Repo, branch: &str, (old, new): (&str, &str)) -> bool {
    let Some(folder) = folder_of(repo) else {
        return false;
    };
    if untouched(git, &folder, branch, old).is_none() {
        return false;
    }
    // the new head comes from origin, as a fetch of yours would bring it
    let fetched = git
        .run(
            &folder,
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "origin",
                &format!("refs/heads/{branch}"),
            ],
        )
        .is_ok()
        && ask(git, &folder, &["rev-parse", "FETCH_HEAD"]).as_deref() == Some(new);
    if !fetched {
        return false;
    }
    // again: you may have worked on it during the fetch
    let Some(places) = untouched(git, &folder, branch, old) else {
        return false;
    };
    match places.first() {
        Some(place) => git.run(place, &["reset", "--quiet", "--keep", new]).is_ok(),
        None => git
            .run(
                &folder,
                &[
                    "update-ref",
                    "-m",
                    "PR Watch: the pushed head",
                    &format!("refs/heads/{branch}"),
                    new,
                    old,
                ],
            )
            .is_ok(),
    }
}
