use std::path::Path;

use prw_core::git::{self, Files, Git};
use prw_core::log::OrLog;
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;

use crate::checkout::Checkout;
use crate::Error;

pub struct Stopped<'a> {
    folder: &'a Path,
    git: &'a dyn Git,
}

impl<'a> Stopped<'a> {
    pub fn at(folder: &'a Path, git: &'a dyn Git) -> Stopped<'a> {
        Stopped { folder, git }
    }

    pub fn unmerged(&self) -> Result<Vec<String>, Error> {
        self.files(Files::Unmerged)
    }

    fn files(&self, which: Files) -> Result<Vec<String>, Error> {
        self.git
            .files(self.folder, which)
            .map_err(|why| Error::Git(git::said(why)))
    }

    pub fn is(&self) -> bool {
        self.folder.exists() && self.git.rebasing(self.folder)
    }

    pub fn holds_only_the_rebase(&self) -> bool {
        let (Ok(clash), Ok(unsaved), Ok(staged), Ok(replayed)) = (
            self.unmerged(),
            self.files(Files::Unsaved),
            self.files(Files::Staged),
            self.files(Files::Replayed),
        ) else {
            return false;
        };
        unsaved.iter().all(|file| clash.contains(file))
            && staged
                .iter()
                .all(|file| clash.contains(file) || replayed.contains(file))
    }

    pub fn holds_no_work_of_its_own(&self) -> bool {
        if self.is() {
            return self.holds_only_the_rebase();
        }
        [Files::Unsaved, Files::Staged]
            .into_iter()
            .all(|which| self.files(which).is_ok_and(|files| files.is_empty()))
    }

    pub fn give_up(&self, ctx: &Ctx, key: &str) {
        if !self.is() {
            return;
        }
        if PullRequest::read(ctx, key)
            .ok()
            .flatten()
            .is_some_and(|pr| pr.is_stopped())
        {
            return;
        }
        let ours_to_give_up = match Checkout::session_in(ctx, self.folder).map(|one| one.kind) {
            None => true,
            Some(Kind::Conflict | Kind::Mine) => false,
            Some(_) => self.holds_only_the_rebase(),
        };
        if ours_to_give_up {
            self.git.rebase_abort(self.folder).or_log("rebase abort");
        }
    }
}

#[cfg(test)]
#[path = "tests/stopped.rs"]
mod tests;
