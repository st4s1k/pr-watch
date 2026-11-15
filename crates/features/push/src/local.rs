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

/// Your folder of a repo, looked at with git.
pub struct Local<'a> {
    git: &'a Git,
    folder: PathBuf,
}

impl<'a> Local<'a> {
    /// Your folder of the repo, when one is set with it and it is there.
    pub fn of(git: &'a Git, repo: &Repo) -> Option<Local<'a>> {
        let folder = (!repo.folder.is_empty())
            .then(|| repo.your_folder())
            .flatten()?;
        Some(Local { git, folder })
    }

    fn ask(&self, dir: &Path, args: &[&str]) -> Option<String> {
        self.git.run_env(dir, args, &[NO_LAZY_FETCH]).ok()
    }

    fn tip(&self, branch: &str) -> Option<String> {
        self.ask(
            &self.folder,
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
    fn worktrees(&self) -> Vec<(PathBuf, Option<String>)> {
        let listing = self
            .ask(&self.folder, &["worktree", "list", "--porcelain"])
            .unwrap_or_default();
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
    fn checkouts(&self, branch: &str) -> Vec<PathBuf> {
        let reference = format!("refs/heads/{branch}");
        self.worktrees()
            .into_iter()
            .filter(|(_, held)| held.as_deref() == Some(reference.as_str()))
            .map(|(place, _)| place)
            .collect()
    }

    /// True while a rebase of this branch of yours runs in a worktree (its HEAD is detached then).
    fn rebasing(&self, branch: &str) -> bool {
        let reference = format!("refs/heads/{branch}");
        self.worktrees().iter().any(|(place, _)| {
            ["rebase-merge", "rebase-apply"].iter().any(|state| {
                self.ask(
                    place,
                    &["rev-parse", "--git-path", &format!("{state}/head-name")],
                )
                .and_then(|path| std::fs::read_to_string(place.join(path)).ok())
                .is_some_and(|name| name.trim() == reference)
            })
        })
    }

    fn dirty(&self, places: &[PathBuf]) -> bool {
        places.iter().any(|place| {
            self.ask(place, &["status", "--porcelain", "--untracked-files=no"])
                .is_none_or(|changes| !changes.is_empty())
        })
    }

    /// Why your own checkout forbids a push of `branch` now, if it does. `clone` has the commits on GitHub (the PR's
    /// worktree): a local tip it lacks, or one that is in neither of `heads` (the staged head and the origin head it
    /// read, they differ after a rebase), has commits that are not there.
    pub fn problem(
        git: &Git,
        repo: &Repo,
        clone: &Path,
        branch: &str,
        heads: [&str; 2],
    ) -> Option<String> {
        let local = Local::of(git, repo)?;
        if let Some(tip) = local.tip(branch) {
            let within = |head: &str| {
                tip == head
                    || git
                        .run(clone, &["merge-base", "--is-ancestor", &tip, head])
                        .is_ok()
            };
            if !heads.iter().any(|head| within(head)) {
                return Some(format!(
                    "your local branch {branch} has commits not on GitHub"
                ));
            }
        }
        if local.dirty(&local.checkouts(branch)) {
            return Some(format!("your checkout of {branch} has uncommitted changes"));
        }
        local
            .rebasing(branch)
            .then(|| format!("you are rebasing {branch} in your checkout"))
    }

    /// The checkouts of your branch when it sits at `old`, none has uncommitted changes and no rebase of it runs.
    fn untouched(&self, branch: &str, old: &str) -> Option<Vec<PathBuf>> {
        let places = self.checkouts(branch);
        (self.tip(branch).as_deref() == Some(old) && !self.dirty(&places) && !self.rebasing(branch))
            .then_some(places)
    }

    /// After the push of `new` over `old`: true when your local branch went to the new head.
    pub fn follow(git: &Git, repo: &Repo, branch: &str, old: &str, new: &str) -> bool {
        let Some(local) = Local::of(git, repo) else {
            return false;
        };
        if local.untouched(branch, old).is_none() {
            return false;
        }
        // the new head comes from origin, as a fetch of yours would bring it
        let fetched = git
            .run(
                &local.folder,
                &[
                    "fetch",
                    "--quiet",
                    "--no-tags",
                    "origin",
                    &format!("refs/heads/{branch}"),
                ],
            )
            .is_ok()
            && local
                .ask(&local.folder, &["rev-parse", "FETCH_HEAD"])
                .as_deref()
                == Some(new);
        if !fetched {
            return false;
        }
        // again: you may have worked on it during the fetch
        let Some(places) = local.untouched(branch, old) else {
            return false;
        };
        match places.first() {
            Some(place) => git.run(place, &["reset", "--quiet", "--keep", new]).is_ok(),
            None => git
                .run(
                    &local.folder,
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
}
