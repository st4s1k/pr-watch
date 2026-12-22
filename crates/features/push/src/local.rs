use std::path::{Path, PathBuf};

use prw_core::git::{Failed, Git};
use prw_types::settings::Repo;
use prw_types::CommitSha;

pub struct Local<'a> {
    git: &'a dyn Git,
    folder: PathBuf,
}

impl<'a> Local<'a> {
    pub fn of(git: &'a dyn Git, repo: &Repo) -> Option<Local<'a>> {
        let folder = (!repo.folder.is_empty())
            .then(|| repo.your_folder())
            .flatten()?;
        Some(Local { git, folder })
    }

    fn tip(&self, branch: &str) -> Option<CommitSha> {
        self.git
            .resolve(&self.folder, &format!("refs/heads/{branch}"))
    }

    fn checkouts(&self, branch: &str) -> Result<Vec<PathBuf>, Failed> {
        let reference = format!("refs/heads/{branch}");
        Ok(self
            .git
            .worktrees(&self.folder)?
            .into_iter()
            .filter(|(_, held)| held.as_deref() == Some(reference.as_str()))
            .map(|(place, _)| place)
            .collect())
    }

    fn rebasing(&self, branch: &str) -> Result<bool, Failed> {
        let reference = format!("refs/heads/{branch}");
        for (place, _) in self.git.worktrees(&self.folder)? {
            if self.git.rebasing_branch(&place)?.as_ref() == Some(&reference) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn dirty(&self, places: &[PathBuf]) -> bool {
        places.iter().any(|place| !self.git.clean(place))
    }

    pub fn problem(
        git: &dyn Git,
        repo: &Repo,
        clone: &Path,
        branch: &str,
        heads: [&str; 2],
    ) -> Option<String> {
        let local = Local::of(git, repo)?;
        if let Some(tip) = local.tip(branch) {
            let within =
                |head: &str| tip.as_str() == head || git.is_ancestor(clone, tip.as_str(), head);
            if !heads.iter().any(|head| within(head)) {
                return Some(format!(
                    "your local branch {branch} has commits not on GitHub"
                ));
            }
        }
        local.held(branch).unwrap_or_else(|why| {
            Some(format!(
                "your checkouts of {branch} could not be read: {why}"
            ))
        })
    }

    fn held(&self, branch: &str) -> Result<Option<String>, Failed> {
        if self.dirty(&self.checkouts(branch)?) {
            return Ok(Some(format!(
                "your checkout of {branch} has uncommitted changes"
            )));
        }
        Ok(self
            .rebasing(branch)?
            .then(|| format!("you are rebasing {branch} in your checkout")))
    }

    fn untouched(&self, branch: &str, old: &str) -> Option<Vec<PathBuf>> {
        let places = self.checkouts(branch).ok()?;
        (self.tip(branch).as_ref().map(CommitSha::as_str) == Some(old)
            && !self.dirty(&places)
            && matches!(self.rebasing(branch), Ok(false)))
        .then_some(places)
    }

    pub fn follow(git: &dyn Git, repo: &Repo, branch: &str, old: &str, new: &CommitSha) -> bool {
        let Some(local) = Local::of(git, repo) else {
            return false;
        };
        if local.untouched(branch, old).is_none() {
            return false;
        }
        let fetched = git.fetch_branch(&local.folder, branch).is_ok()
            && git.resolve(&local.folder, "FETCH_HEAD").as_ref() == Some(new);
        if !fetched {
            return false;
        }
        let Some(places) = local.untouched(branch, old) else {
            return false;
        };
        match places.first() {
            Some(place) => git.reset_keep(place, new),
            None => old
                .parse()
                .is_ok_and(|old| git.move_branch(&local.folder, branch, new, &old)),
        }
    }
}

#[cfg(test)]
#[path = "tests/local.rs"]
mod tests;
