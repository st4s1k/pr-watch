use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::settings::Repo;

const NO_LAZY_FETCH: (&str, &str) = ("GIT_NO_LAZY_FETCH", "1");

pub struct Local<'a> {
    git: &'a Git,
    folder: PathBuf,
}

impl<'a> Local<'a> {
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

    fn checkouts(&self, branch: &str) -> Vec<PathBuf> {
        let reference = format!("refs/heads/{branch}");
        self.worktrees()
            .into_iter()
            .filter(|(_, held)| held.as_deref() == Some(reference.as_str()))
            .map(|(place, _)| place)
            .collect()
    }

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

    fn untouched(&self, branch: &str, old: &str) -> Option<Vec<PathBuf>> {
        let places = self.checkouts(branch);
        (self.tip(branch).as_deref() == Some(old) && !self.dirty(&places) && !self.rebasing(branch))
            .then_some(places)
    }

    pub fn follow(git: &Git, repo: &Repo, branch: &str, old: &str, new: &str) -> bool {
        let Some(local) = Local::of(git, repo) else {
            return false;
        };
        if local.untouched(branch, old).is_none() {
            return false;
        }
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
