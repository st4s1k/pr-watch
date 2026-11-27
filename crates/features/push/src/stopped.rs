use std::path::Path;

use prw_core::git::{self, Files, Git};
use prw_core::gitcli::GitCli;
use prw_core::session::Kind;
use prw_pr::engine::Ctx;

use crate::checkout::Checkout;
use crate::Error;

pub struct Stopped<'a>(pub &'a Path);

impl Stopped<'_> {
    pub fn unmerged(&self, git: &dyn Git) -> Result<Vec<String>, Error> {
        self.files(git, Files::Unmerged)
    }

    fn files(&self, git: &dyn Git, which: Files) -> Result<Vec<String>, Error> {
        git.files(self.0, which)
            .map_err(|why| Error::Git(git::said(why)))
    }

    pub fn is(&self) -> bool {
        self.0.exists() && GitCli::find().is_ok_and(|git| git.rebasing(self.0))
    }

    pub fn holds_only_the_rebase(&self) -> bool {
        let Ok(git) = GitCli::find() else {
            return false;
        };
        let (Ok(clash), Ok(unsaved), Ok(staged), Ok(replayed)) = (
            self.unmerged(&git),
            self.files(&git, Files::Unsaved),
            self.files(&git, Files::Staged),
            self.files(&git, Files::Replayed),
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
        let Ok(git) = GitCli::find() else {
            return false;
        };
        [Files::Unsaved, Files::Staged]
            .into_iter()
            .all(|which| self.files(&git, which).is_ok_and(|files| files.is_empty()))
    }

    pub fn give_up(&self, ctx: &Ctx) {
        let Ok(git) = GitCli::find() else { return };
        if !self.is() {
            return;
        }
        let ours_to_give_up = match Checkout::session_in(ctx, self.0).map(|one| one.kind) {
            None => true,
            Some(Kind::Conflict | Kind::Mine) => false,
            Some(_) => self.holds_only_the_rebase(),
        };
        if ours_to_give_up {
            let _ = git.rebase_abort(self.0);
        }
    }
}
